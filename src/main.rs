mod cli;
mod matcher;
mod printer;
mod search;
mod walk;

use std::fs::File;
use std::io::{self, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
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
    let pattern = args.pattern.to_string_lossy();
    let invalid_pattern =
        |reason: String| anyhow!("invalid pattern '{}': {reason}", one_line(&pattern));
    let regex = match args.pattern.to_str() {
        Some(pattern) => {
            matcher::build(pattern, &args.matcher_options()).map_err(invalid_pattern)?
        }
        None => return Err(invalid_pattern("not valid UTF-8".to_string())),
    };

    let stdin_only = [PathBuf::from("-")];
    let paths = if args.paths.is_empty() {
        &stdin_only[..]
    } else {
        &args.paths[..]
    };

    let options = args.search_options();
    let quiet = matches!(options.output, search::Output::Quiet);
    let out = NoColor::new(BufWriter::new(io::stdout().lock()));
    let mut printer = printer::Printer::new(out, args.printer_options());
    let mut selected = false;
    let mut file_failed = false;
    // An error from here is a failure to write the output.
    let mut search_files = || -> io::Result<()> {
        for path in paths {
            let is_stdin = path.as_os_str() == "-";
            let name = if is_stdin {
                Path::new(STDIN_NAME)
            } else {
                path
            };
            printer.begin_file(name);
            let found = if is_stdin {
                search::search(io::stdin().lock(), &regex, &options, &mut printer)
            } else {
                // Failing to open a file counts as failing to read it.
                File::open(path).map_err(search::Error::Read).and_then(|file| {
                    search::search(BufReader::new(file), &regex, &options, &mut printer)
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
