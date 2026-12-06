mod cli;
mod matcher;
mod printer;
mod search;
mod walk;

use std::fs::File;
use std::io::{self, BufReader, BufWriter, Write};
use std::path::Path;
use std::process::ExitCode;

use anyhow::anyhow;
use termcolor::NoColor;

/// What standard input is called in file-name prefixes and messages, as in
/// grep.
const STDIN_NAME: &str = "(standard input)";

fn main() -> ExitCode {
    let args = match cli::Args::from_command_line() {
        Ok(args) => args,
        Err(usage_error) => return fail(&one_line(&usage_error)),
    };
    match run(&args) {
        Ok(exit_code) => exit_code,
        Err(err) => fail(&err.to_string()),
    }
}

/// Reports the failure that ends the run, and gives its exit code.
fn fail(message: &str) -> ExitCode {
    report(message);
    ExitCode::from(2)
}

/// Prints the one line that reports a failure.
fn report(message: &str) {
    // `eprintln!` panics when stderr cannot be written, which would exit 101.
    let _ = writeln!(io::stderr(), "minigrep: {message}");
}

/// Runs the search and gives the exit code. Standard input is searched for the
/// path `-`, and when no path is given. A file that cannot be read is reported
/// here and the files after it are still searched. An error that ends the run
/// comes back as a complete one-line message.
fn run(args: &cli::Args) -> anyhow::Result<ExitCode> {
    let patterns = args.patterns();
    let patterns: Vec<&[u8]> = patterns.iter().map(|p| p.as_encoded_bytes()).collect();
    let matcher = matcher::build(&patterns, &args.matcher_options()).map_err(|err| {
        let mut message = format!("invalid pattern '{}'", one_line(&err.pattern));
        // Only `-e` can give more than one pattern argument.
        if let Some(argument) = err.argument {
            message.push_str(&format!(" in the {} -e", ordinal(argument)));
        }
        if let Some(line) = err.line {
            message.push_str(&format!(" on line {line}"));
        }
        if let Some(place) = err.place {
            message.push_str(&format!(" at {place}"));
        }
        anyhow!("{message}: {}", err.reason)
    })?;

    let stdin_only = [Path::new("-")];
    let files = args.files();
    let paths = if files.is_empty() {
        &stdin_only[..]
    } else {
        &files[..]
    };

    let options = args.search_options();
    let quiet = matches!(options.output, search::Output::Quiet);
    let out = NoColor::new(BufWriter::new(io::stdout().lock()));
    let mut printer = printer::Printer::new(out, args.printer_options());
    let mut selected = false;
    let mut file_failed = false;
    // An error from here is a failure to write the output.
    let mut search_files = || -> io::Result<()> {
        for &path in paths {
            let is_stdin = path.as_os_str() == "-";
            let name = if is_stdin {
                Path::new(STDIN_NAME)
            } else {
                path
            };
            printer.begin_file(name);
            let found = if is_stdin {
                search::search(io::stdin().lock(), &matcher, &options, &mut printer)
            } else {
                // Failing to open a file counts as failing to read it.
                File::open(path).map_err(search::Error::Read).and_then(|file| {
                    search::search(BufReader::new(file), &matcher, &options, &mut printer)
                })
            };
            match found {
                Ok(found) => {
                    selected |= found;
                    // One selected line settles a quiet run, so the inputs
                    // after this one are not opened.
                    if quiet && selected {
                        break;
                    }
                }
                Err(search::Error::Read(err)) => {
                    // The lines found so far go out first, so that on a
                    // terminal the message comes after them, where the file
                    // would have been.
                    let flushed = printer.flush();
                    report(&file_error(name, &err));
                    file_failed = true;
                    flushed?;
                }
                Err(search::Error::Write(err)) => return Err(err),
            }
        }
        printer.flush()
    };
    if let Err(err) = search_files() {
        // A reader that went away, as in `minigrep foo file | head`, ends the
        // run without an error.
        if err.kind() != io::ErrorKind::BrokenPipe {
            return Err(write_error(&err));
        }
        // The exit code is then the one for a selected line. Lines and file
        // names are only written when a line was selected, so there was one.
        // With `-c` the line that failed can be a count of 0, and the rule
        // stays the same.
        selected = true;
    }

    // As in grep, a quiet run that found a line is a success even if an input
    // before that line could not be read.
    Ok(if file_failed && !(quiet && selected) {
        ExitCode::from(2)
    } else if selected {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn file_error(path: &Path, err: &io::Error) -> String {
    format!("{}: {}", one_line(&path.to_string_lossy()), reason(err))
}

fn write_error(err: &io::Error) -> anyhow::Error {
    anyhow!("write error: {}", reason(err))
}

/// `number` as it is said of the place in a row: `1st`, `2nd`, `3rd`, `4th`.
fn ordinal(number: usize) -> String {
    let suffix = match (number % 10, number % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{number}{suffix}")
}

/// What went wrong, without the ` (os error N)` that std adds to OS errors.
fn reason(err: &io::Error) -> String {
    let text = err.to_string();
    let suffix = err.raw_os_error().map(|code| format!(" (os error {code})"));
    match suffix.and_then(|suffix| text.strip_suffix(&suffix)) {
        Some(plain) => plain.to_string(),
        None => text,
    }
}

/// `text` with control characters escaped, so a file name or pattern that
/// holds a newline cannot split a message over several lines.
fn one_line(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_control() {
            escaped.extend(c.escape_default());
        } else {
            escaped.push(c);
        }
    }
    escaped
}
