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

fn main() -> ExitCode {
    let args = match cli::Args::from_command_line() {
        Ok(args) => args,
        Err(usage_error) => return fail(&one_line(&usage_error)),
    };
    match run(&args) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(err) => fail(&err.to_string()),
    }
}

/// Prints the one line that reports a failure, and gives its exit code.
fn fail(message: &str) -> ExitCode {
    // `eprintln!` panics when stderr cannot be written, which would exit 101.
    let _ = writeln!(io::stderr(), "minigrep: {message}");
    ExitCode::from(2)
}

/// Runs the search. `Ok(true)` means at least one line matched. Every error is
/// a complete one-line message.
fn run(args: &cli::Args) -> anyhow::Result<bool> {
    let pattern = args.pattern.to_string_lossy();
    let invalid_pattern =
        |reason: String| anyhow!("invalid pattern '{}': {reason}", one_line(&pattern));
    let regex = match args.pattern.to_str() {
        Some(pattern) => {
            matcher::build(pattern, &args.matcher_options()).map_err(invalid_pattern)?
        }
        None => return Err(invalid_pattern("not valid UTF-8".to_string())),
    };

    let path = &args.path;
    let file = File::open(path).map_err(|err| file_error(path, &err))?;

    let mut out = NoColor::new(BufWriter::new(io::stdout().lock()));
    let mut printer = printer::Printer::new(&mut out, args.printer_options());
    let matched = match search::search(BufReader::new(file), &regex, &mut printer) {
        Ok(matched) => matched,
        Err(search::Error::Read(err)) => return Err(file_error(path, &err)),
        Err(search::Error::Write(err)) => return write_failed(&err),
    };
    match out.flush() {
        Ok(()) => Ok(matched),
        Err(err) => write_failed(&err),
    }
}

/// The outcome of a run whose output could not be written. A reader that went
/// away, as in `minigrep foo file | head`, ends the run without an error: the
/// result is `Ok(true)` because only a matching line is ever written.
fn write_failed(err: &io::Error) -> anyhow::Result<bool> {
    if err.kind() == io::ErrorKind::BrokenPipe {
        Ok(true)
    } else {
        Err(write_error(err))
    }
}

fn file_error(path: &Path, err: &io::Error) -> anyhow::Error {
    anyhow!("{}: {}", one_line(&path.to_string_lossy()), reason(err))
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
