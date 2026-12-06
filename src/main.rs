mod cli;
mod matcher;
mod printer;
mod search;
mod walk;

use std::fs::File;
use std::io::{self, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::anyhow;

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

/// Runs the search and gives the exit code. `walk.rs` says what the paths on
/// the command line stand for. A file or folder that cannot be read is
/// reported here and the files after it are still searched. An error that
/// ends the run comes back as a complete one-line message.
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

    let walk = walk::Walk::new(&args.walk_options()).map_err(|err| {
        let glob = one_line(&err.glob);
        anyhow!("invalid glob '{glob}' for {}: {}", err.flag, err.reason)
    })?;

    // The pattern and the globs have been looked at, so a mistake in them is
    // still reported.
    if args.selects_nothing() {
        return Ok(ExitCode::from(1));
    }

    let paths = args.files();
    let options = args.search_options();
    let folder_options = args.search_options_under_a_folder();
    let quiet = matches!(options.output, search::Output::Quiet);
    let mut printer_options = args.printer_options();
    printer_options.file_name |= walk.only_a_folder(&paths);
    // Only printed lines can feed a search of the file they are written to.
    let output_file = match options.output {
        search::Output::Lines => output_file(),
        _ => None,
    };
    let mut printer = printer::Printer::stdout(printer_options, args.coloring());
    let mut selected = false;
    let mut file_failed = false;
    // An error from here is a failure to write the output.
    let mut search_files = || -> io::Result<()> {
        for input in walk.inputs(&paths) {
            let (name, found) = match input {
                walk::Input::Stdin => {
                    let name = PathBuf::from(STDIN_NAME);
                    printer.begin_file(&name);
                    let stdin = io::stdin().lock();
                    (name, search::search(stdin, &matcher, &options, &mut printer))
                }
                walk::Input::File { path, named } => {
                    printer.begin_file(&path);
                    let options = if named { &options } else { &folder_options };
                    // Failing to open a file counts as failing to read it.
                    let file = open(&path, output_file).map_err(search::Error::Read);
                    let found = file.and_then(|file| {
                        search::search(BufReader::new(file), &matcher, options, &mut printer)
                    });
                    (path, found)
                }
                walk::Input::Failed { path, error } => (path, Err(search::Error::Read(error))),
            };
            match found {
                Ok(found) => {
                    if found == search::Found::InBinary {
                        // In place of the lines, and where they would have
                        // been. Not a failure: the exit code is that of a
                        // selected line.
                        let flushed = printer.flush();
                        report(&format!("{}: binary file matches", file_name(&name)));
                        flushed?;
                    }
                    selected |= found != search::Found::Nothing;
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
                    report(&file_error(&name, &err));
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

/// What tells one file from every other: its device and its number there.
type FileId = (u64, u64);

/// The file standard output goes to, if it goes to a regular file.
#[cfg(unix)]
fn output_file() -> Option<FileId> {
    use std::os::fd::AsFd;

    let stdout = io::stdout().as_fd().try_clone_to_owned().ok()?;
    let metadata = File::from(stdout).metadata().ok()?;
    metadata.is_file().then(|| file_id(&metadata))
}

#[cfg(not(unix))]
fn output_file() -> Option<FileId> {
    None
}

#[cfg(unix)]
fn file_id(metadata: &std::fs::Metadata) -> FileId {
    use std::os::unix::fs::MetadataExt;

    (metadata.dev(), metadata.ino())
}

/// Opens a file to search. The file the output is written to is turned down,
/// as in grep: the lines found in it would be written to it and found again,
/// until the disk is full.
fn open(path: &Path, output_file: Option<FileId>) -> io::Result<File> {
    let file = File::open(path)?;
    #[cfg(unix)]
    if let Some(output_file) = output_file {
        if file_id(&file.metadata()?) == output_file {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "input file is also the output",
            ));
        }
    }
    #[cfg(not(unix))]
    let _ = output_file;
    Ok(file)
}

fn file_error(path: &Path, err: &io::Error) -> String {
    format!("{}: {}", file_name(path), reason(err))
}

/// The name of an input as it is shown in a message.
fn file_name(path: &Path) -> String {
    one_line(&path.to_string_lossy())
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
