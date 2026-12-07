mod cli;
mod matcher;
mod printer;
mod search;
mod threads;
mod walk;

use std::fs::File;
use std::io::{self, BufReader, Write};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;

use anyhow::anyhow;

use crate::threads::Turn;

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
    // The files found under a folder are searched on other threads, each
    // with its output held until the files before it have been written.
    let holder = printer.holder(HELD_OUTPUT);
    let threads = holder.map_or(0, |_| worker_threads(args.threads()));
    let is_for_worker =
        |input: &walk::Input| matches!(input, walk::Input::File { named: false, .. });
    let worker = || {
        // A regex is fastest on the thread that used it first, so each
        // thread has its own.
        let matcher = matcher.clone();
        let options = &folder_options;
        move |input| search_ahead(input, &matcher, options, holder, output_file)
    };
    // Takes in one input in its turn. An error is a failure to write the
    // output, and `true` ends the run.
    let mut settle = |turn: Turn<walk::Input, Ahead>| -> io::Result<bool> {
        let (name, found) = match turn {
            Turn::Done(Ahead::Searched { path, held, found }) => {
                printer.write_held(&held)?;
                (path, found)
            }
            Turn::Item(input) | Turn::Done(Ahead::TooMuch(input)) => match input {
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
                walk::Input::Warning { path, reason } => {
                    // Said in its place, like a failure, and no more than
                    // said: the exit code is not changed by it. The reason
                    // holds a line of an ignore file, which can hold
                    // anything.
                    let flushed = printer.flush();
                    report(&format!("{}: {}", file_name(&path), one_line(&reason)));
                    flushed?;
                    return Ok(false);
                }
            },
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
                // One selected line settles a quiet run, so nothing is done
                // with the inputs after this one.
                Ok(quiet && selected)
            }
            Err(search::Error::Read(err)) => {
                // The lines found so far go out first, so that on a
                // terminal the message comes after them, where the file
                // would have been.
                let flushed = printer.flush();
                report(&file_error(&name, &err));
                file_failed = true;
                flushed?;
                Ok(false)
            }
            Err(search::Error::Write(err)) => Err(err),
        }
    };
    let inputs = walk.inputs(&paths);
    let outcome = threads::in_order(inputs, threads, is_for_worker, worker, |turn| {
        match settle(turn) {
            Ok(false) => ControlFlow::Continue(()),
            Ok(true) => ControlFlow::Break(Ok(())),
            Err(err) => ControlFlow::Break(Err(err)),
        }
    });
    let searched = match outcome {
        ControlFlow::Break(Err(err)) => Err(err),
        _ => printer.flush(),
    };
    if let Err(err) = searched {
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

/// The most output of one file that is held in memory while the file waits
/// for its turn. A file that prints more is searched again when its turn has
/// come, straight to the output.
const HELD_OUTPUT: usize = 1 << 20;

/// How many threads search the files found under a folder, when `-j` asked
/// for `asked` threads in all: that many but one. Unless it asked, there is
/// a thread in all for each core. The one that does not search is the
/// thread that walks the folders and writes the output, which has about as
/// much to do as a searching thread when the files are small. With one
/// thread in all there is no other, and the files are searched in turn as
/// they are found.
fn worker_threads(asked: Option<usize>) -> usize {
    let cores = || thread::available_parallelism().map_or(1, |cores| cores.get());
    asked.unwrap_or_else(cores).saturating_sub(1)
}

/// What a worker thread made of a file found under a folder.
enum Ahead {
    /// It was searched. What it printed is held, to be written in its turn.
    Searched {
        path: PathBuf,
        held: printer::Held,
        found: Result<search::Found, search::Error>,
    },
    /// It printed more than is held in memory, so it is still to be
    /// searched.
    TooMuch(walk::Input),
}

/// Searches a file found under a folder, on a worker thread, with its
/// output held in memory.
fn search_ahead(
    input: walk::Input,
    matcher: &matcher::Matcher,
    options: &search::Options,
    holder: Option<printer::Holder>,
    output_file: Option<FileId>,
) -> Ahead {
    let (walk::Input::File { path, .. }, Some(holder)) = (&input, holder) else {
        return Ahead::TooMuch(input);
    };
    let mut printer = holder.printer(path);
    // Failing to open a file counts as failing to read it.
    let file = open(path, output_file).map_err(search::Error::Read);
    let found = file.and_then(|file| {
        search::search(BufReader::new(file), matcher, options, &mut printer)
    });
    match found {
        // Only the limit makes a write into memory fail.
        Err(search::Error::Write(_)) => Ahead::TooMuch(input),
        found => Ahead::Searched {
            path: path.clone(),
            held: printer.into_held(),
            found,
        },
    }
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
