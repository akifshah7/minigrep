//! Line handling: reading bytes, splitting lines and selecting the ones to print.

use std::io::{self, BufRead};

use regex::bytes::Regex;
use termcolor::WriteColor;

use crate::printer::Printer;

/// Which side of a search failed, so the caller can name the input only when
/// reading it was the problem.
#[derive(Debug)]
pub enum Error {
    Read(io::Error),
    Write(io::Error),
}

/// Prints every line of `input` that matches `regex`. Returns whether any did.
pub fn search<R: BufRead, W: WriteColor>(
    mut input: R,
    regex: &Regex,
    printer: &mut Printer<W>,
) -> Result<bool, Error> {
    let mut line = Vec::new();
    let mut number = 0u64;
    let mut matched = false;
    loop {
        line.clear();
        if input.read_until(b'\n', &mut line).map_err(Error::Read)? == 0 {
            return Ok(matched);
        }
        number += 1;
        if regex.is_match(strip_terminator(&line)) {
            matched = true;
            printer.matched(number, &line).map_err(Error::Write)?;
        }
    }
}

/// The line without its `\n` or `\r\n`, so that `$` matches before either.
fn strip_terminator(line: &[u8]) -> &[u8] {
    let line = line.strip_suffix(b"\n").unwrap_or(line);
    line.strip_suffix(b"\r").unwrap_or(line)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::printer;
    use termcolor::NoColor;

    fn run(pattern: &str, line_number: bool, input: &[u8]) -> (bool, Vec<u8>) {
        let regex = Regex::new(pattern).unwrap();
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, printer::Options { line_number });
        let matched = search(input, &regex, &mut printer).unwrap();
        (matched, out.into_inner())
    }

    #[test]
    fn prints_only_matching_lines() {
        let (matched, out) = run("o+", false, b"foo\nbar\nboo\n");
        assert!(matched);
        assert_eq!(out, b"foo\nboo\n");
    }

    #[test]
    fn no_match_prints_nothing() {
        assert_eq!(run("x", false, b"foo\nbar\n"), (false, Vec::new()));
    }

    #[test]
    fn empty_input() {
        assert_eq!(run("", false, b""), (false, Vec::new()));
    }

    #[test]
    fn line_numbers_start_at_one_and_count_every_line() {
        let (_, out) = run("a", true, b"a\n\nb\nba\n");
        assert_eq!(out, b"1:a\n4:ba\n");
    }

    #[test]
    fn empty_lines_can_match() {
        let (_, out) = run("^$", true, b"a\n\n\r\nb\n");
        assert_eq!(out, b"2:\n3:\r\n");
    }

    #[test]
    fn last_line_without_newline() {
        let (matched, out) = run("b$", true, b"a\nb");
        assert!(matched);
        assert_eq!(out, b"2:b\n");
    }

    #[test]
    fn crlf_is_not_part_of_the_matched_text_and_is_kept_in_the_output() {
        let (_, out) = run("^foo$", false, b"foo\r\nbar\r\nfoo\n");
        assert_eq!(out, b"foo\r\nfoo\n");
    }

    #[test]
    fn a_lone_carriage_return_inside_a_line_is_ordinary_text() {
        let (_, out) = run("a\rb", false, b"a\rb\n");
        assert_eq!(out, b"a\rb\n");
    }

    #[test]
    fn invalid_utf8_passes_through_unchanged() {
        let (_, out) = run("foo", true, b"ok\n\xff foo \xfe\n");
        assert_eq!(out, b"2:\xff foo \xfe\n");
    }

    #[test]
    fn read_and_write_failures_are_told_apart() {
        struct Failing;
        impl io::Read for Failing {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("read failed"))
            }
        }
        impl io::Write for Failing {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::Error::other("write failed"))
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        let regex = Regex::new("a").unwrap();
        let options = || printer::Options { line_number: false };

        let mut printer = Printer::new(NoColor::new(Vec::new()), options());
        let result = search(io::BufReader::new(Failing), &regex, &mut printer);
        assert!(matches!(result, Err(Error::Read(_))));

        let mut printer = Printer::new(NoColor::new(Failing), options());
        let result = search(&b"a\n"[..], &regex, &mut printer);
        assert!(matches!(result, Err(Error::Write(_))));
    }
}
