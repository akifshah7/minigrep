//! Line handling: reading bytes, splitting lines and selecting the ones to print.

use std::io::{self, BufRead};

use termcolor::WriteColor;

use crate::matcher::Matcher;
use crate::printer::Printer;

/// Which side of a search failed, so the caller can name the input only when
/// reading it was the problem.
#[derive(Debug)]
pub enum Error {
    Read(io::Error),
    Write(io::Error),
}

/// What is printed for an input.
pub enum Output {
    /// Each selected line.
    Lines,
    /// The number of selected lines.
    Count,
    /// The name of the input, if it has a selected line.
    FileName,
    /// Nothing. Only whether there is a selected line is of interest.
    Quiet,
}

pub struct Options {
    pub output: Output,
    /// Select the lines that do not match, in place of the ones that do.
    pub invert: bool,
}

/// Searches `input` and prints what `options` asks for. The lines that match
/// `matcher` are the selected ones, unless `options` inverts that. Returns
/// whether any line was selected.
pub fn search<R: BufRead, W: WriteColor>(
    mut input: R,
    matcher: &Matcher,
    options: &Options,
    printer: &mut Printer<W>,
) -> Result<bool, Error> {
    let mut line = Vec::new();
    let mut number = 0u64;
    let mut selected = 0u64;
    loop {
        line.clear();
        if input.read_until(b'\n', &mut line).map_err(Error::Read)? == 0 {
            break;
        }
        number += 1;
        if matcher.is_match(strip_terminator(&line)) != options.invert {
            selected += 1;
            match options.output {
                Output::Lines => printer.selected(number, &line).map_err(Error::Write)?,
                Output::Count => {}
                // One selected line is enough for these two, so the rest of
                // the input is not read.
                Output::FileName => {
                    printer.file_name_only().map_err(Error::Write)?;
                    break;
                }
                Output::Quiet => break,
            }
        }
    }
    if let Output::Count = options.output {
        printer.count(selected).map_err(Error::Write)?;
    }
    Ok(selected > 0)
}

/// The line without its `\n` or `\r\n`, so that `$` matches before either.
/// A `\r` with no `\n` after it is part of the text, also at the end of the
/// input.
fn strip_terminator(line: &[u8]) -> &[u8] {
    match line.strip_suffix(b"\n") {
        Some(line) => line.strip_suffix(b"\r").unwrap_or(line),
        None => line,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{matcher, printer};
    use std::path::Path;
    use termcolor::NoColor;

    const fn options(output: Output, invert: bool) -> Options {
        Options { output, invert }
    }

    fn matching(pattern: &str) -> Matcher {
        let options = matcher::Options {
            ignore_case: false,
            fixed_strings: false,
        };
        matcher::build(&[pattern.as_bytes()], &options).unwrap()
    }

    const LINES: Options = options(Output::Lines, false);
    const COUNT: Options = options(Output::Count, false);
    const FILE_NAME: Options = options(Output::FileName, false);
    const INVERT: Options = options(Output::Lines, true);
    const INVERT_COUNT: Options = options(Output::Count, true);
    const INVERT_FILE_NAME: Options = options(Output::FileName, true);
    const QUIET: Options = options(Output::Quiet, false);
    const INVERT_QUIET: Options = options(Output::Quiet, true);

    fn run_with(
        pattern: &str,
        options: &Options,
        line_number: bool,
        input: &[u8],
    ) -> (bool, Vec<u8>) {
        let matcher = matching(pattern);
        let mut out = NoColor::new(Vec::new());
        let printer_options = printer::Options {
            file_name: false,
            line_number,
        };
        let mut printer = Printer::new(&mut out, printer_options);
        printer.begin_file(Path::new("input.txt"));
        let selected = search(input, &matcher, options, &mut printer).unwrap();
        (selected, out.into_inner())
    }

    fn run(pattern: &str, line_number: bool, input: &[u8]) -> (bool, Vec<u8>) {
        run_with(pattern, &LINES, line_number, input)
    }

    fn count(pattern: &str, input: &[u8]) -> (bool, Vec<u8>) {
        run_with(pattern, &COUNT, false, input)
    }

    fn file_name(pattern: &str, input: &[u8]) -> (bool, Vec<u8>) {
        run_with(pattern, &FILE_NAME, false, input)
    }

    /// With line numbers, to show which lines were selected.
    fn invert(pattern: &str, input: &[u8]) -> (bool, Vec<u8>) {
        run_with(pattern, &INVERT, true, input)
    }

    #[test]
    fn prints_only_matching_lines() {
        let (matched, out) = run("o+", false, b"foo\nbar\nboo\n");
        assert!(matched);
        assert_eq!(out, b"foo\nboo\n");
    }

    #[test]
    fn line_that_matches_several_patterns_is_selected_once() {
        let input = b"foo\nbar\nfoo bar\nbaz\n";
        let (matched, out) = run("bar\nfoo", true, input);
        assert!(matched);
        assert_eq!(out, b"1:foo\n2:bar\n3:foo bar\n");
        assert_eq!(count("bar\nfoo", input), (true, b"3\n".to_vec()));
        assert_eq!(invert("bar\nfoo", input), (true, b"4:baz\n".to_vec()));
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
    fn a_lone_carriage_return_at_the_end_of_the_input_is_ordinary_text() {
        assert_eq!(run("foo$", false, b"foo\r"), (false, Vec::new()));
        let (_, out) = run("^foo\r$", false, b"foo\r");
        assert_eq!(out, b"foo\r\n");
    }

    #[test]
    fn anchors_apply_to_each_line_and_a_match_never_spans_two_lines() {
        let (_, out) = run("^a.*c$", true, b"abc\nxabc\nabcx\nab\nc\nac\r\n");
        assert_eq!(out, b"1:abc\n6:ac\r\n");
        assert_eq!(run("b\\s+c", false, b"ab\nc\n"), (false, Vec::new()));
    }

    #[test]
    fn invalid_utf8_passes_through_unchanged() {
        let (_, out) = run("foo", true, b"ok\n\xff foo \xfe\n");
        assert_eq!(out, b"2:\xff foo \xfe\n");
    }

    #[test]
    fn count_prints_the_number_of_matching_lines_and_not_the_lines() {
        assert_eq!(count("o+", b"foo\nbar\nboo\n"), (true, b"2\n".to_vec()));
    }

    #[test]
    fn count_of_zero_is_printed_and_is_not_a_match() {
        assert_eq!(count("x", b"foo\nbar\n"), (false, b"0\n".to_vec()));
        assert_eq!(count("", b""), (false, b"0\n".to_vec()));
    }

    #[test]
    fn count_is_of_lines_and_not_of_matches_on_a_line() {
        assert_eq!(count("o", b"foo boo\nbar\n"), (true, b"1\n".to_vec()));
    }

    #[test]
    fn count_includes_a_last_line_without_newline_and_crlf_lines() {
        assert_eq!(count("a$", b"a\r\nb\na"), (true, b"2\n".to_vec()));
    }

    #[test]
    fn count_has_no_line_number() {
        let (_, out) = run_with("a", &COUNT, true, b"b\na\n");
        assert_eq!(out, b"1\n");
    }

    /// Input that gives the line `a`, then fails.
    struct FailsLater(bool);
    impl io::Read for FailsLater {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if std::mem::replace(&mut self.0, true) {
                return Err(io::Error::other("read failed"));
            }
            buf[..2].copy_from_slice(b"a\n");
            Ok(2)
        }
    }

    /// Searches `FailsLater` for `a`. Gives the result and what was printed.
    fn search_input_that_fails_later(options: &Options) -> (Result<bool, Error>, Vec<u8>) {
        let matcher = matching("a");
        let printer_options = printer::Options {
            file_name: false,
            line_number: false,
        };
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, printer_options);
        printer.begin_file(Path::new("input.txt"));
        let input = io::BufReader::new(FailsLater(false));
        let result = search(input, &matcher, options, &mut printer);
        (result, out.into_inner())
    }

    #[test]
    fn count_is_not_printed_when_the_input_cannot_be_read_to_the_end() {
        let (result, out) = search_input_that_fails_later(&COUNT);
        assert!(matches!(result, Err(Error::Read(_))));
        assert_eq!(out, b"");
    }

    #[test]
    fn file_name_is_printed_once_however_many_lines_are_selected() {
        assert_eq!(
            file_name("o+", b"foo\nbar\nboo\n"),
            (true, b"input.txt\n".to_vec())
        );
    }

    #[test]
    fn file_name_is_not_printed_when_no_line_is_selected() {
        assert_eq!(file_name("x", b"foo\nbar\n"), (false, Vec::new()));
        assert_eq!(file_name("", b""), (false, Vec::new()));
    }

    #[test]
    fn file_name_is_printed_when_a_last_line_without_newline_is_selected() {
        assert_eq!(file_name("b$", b"a\nb"), (true, b"input.txt\n".to_vec()));
    }

    #[test]
    fn file_name_with_invert_goes_by_the_lines_that_do_not_match() {
        let run = |pattern, input| run_with(pattern, &INVERT_FILE_NAME, false, input);
        assert_eq!(run("o", b"foo\nbar\n"), (true, b"input.txt\n".to_vec()));
        assert_eq!(run("o", b"foo\nboo\n"), (false, Vec::new()));
        assert_eq!(run("o", b""), (false, Vec::new()));
    }

    #[test]
    fn file_name_has_no_line_number() {
        let (_, out) = run_with("a", &FILE_NAME, true, b"b\na\n");
        assert_eq!(out, b"input.txt\n");
    }

    #[test]
    fn input_is_not_read_past_the_line_that_gets_the_file_name_printed() {
        let (result, out) = search_input_that_fails_later(&FILE_NAME);
        assert!(matches!(result, Ok(true)));
        assert_eq!(out, b"input.txt\n");
    }

    #[test]
    fn invert_prints_only_the_lines_that_do_not_match() {
        let (selected, out) = invert("o+", b"foo\nbar\nboo\nbaz\n");
        assert!(selected);
        assert_eq!(out, b"2:bar\n4:baz\n");
    }

    #[test]
    fn invert_selects_nothing_when_every_line_matches() {
        assert_eq!(invert("o", b"foo\nboo\n"), (false, Vec::new()));
        assert_eq!(invert("", b"foo\n\nbar"), (false, Vec::new()));
    }

    #[test]
    fn invert_selects_nothing_from_empty_input() {
        assert_eq!(invert("x", b""), (false, Vec::new()));
    }

    #[test]
    fn invert_selects_empty_lines_and_a_last_line_without_newline() {
        let (_, out) = invert("a", b"a\n\n\r\nb");
        assert_eq!(out, b"2:\n3:\r\n4:b\n");
    }

    #[test]
    fn invert_matches_without_the_line_ending_too() {
        let (_, out) = invert("^foo$", b"foo\r\nfood\r\nfoo\nfoo");
        assert_eq!(out, b"2:food\r\n");
    }

    #[test]
    fn invert_passes_invalid_utf8_through_unchanged() {
        let (_, out) = invert("foo", b"foo\n\xff bar \xfe\r\n");
        assert_eq!(out, b"2:\xff bar \xfe\r\n");
    }

    #[test]
    fn invert_count_is_the_number_of_lines_that_do_not_match() {
        let run = |pattern, input| run_with(pattern, &INVERT_COUNT, true, input);
        assert_eq!(run("o+", b"foo\nbar\nboo\nbaz"), (true, b"2\n".to_vec()));
        assert_eq!(run("o", b"foo\nboo\n"), (false, b"0\n".to_vec()));
        assert_eq!(run("o", b""), (false, b"0\n".to_vec()));
    }

    #[test]
    fn quiet_prints_nothing_and_tells_whether_a_line_was_selected() {
        let quiet = |pattern, input| run_with(pattern, &QUIET, true, input);
        assert_eq!(quiet("o+", b"foo\nbar\nboo\n"), (true, Vec::new()));
        assert_eq!(quiet("b$", b"a\nb"), (true, Vec::new()));
        assert_eq!(quiet("x", b"foo\nbar\n"), (false, Vec::new()));
        assert_eq!(quiet("", b""), (false, Vec::new()));
    }

    #[test]
    fn quiet_with_invert_goes_by_the_lines_that_do_not_match() {
        let quiet = |pattern, input| run_with(pattern, &INVERT_QUIET, true, input);
        assert_eq!(quiet("o", b"foo\nbar\n"), (true, Vec::new()));
        assert_eq!(quiet("o", b"foo\nboo\n"), (false, Vec::new()));
        assert_eq!(quiet("o", b""), (false, Vec::new()));
    }

    #[test]
    fn input_is_not_read_past_the_line_that_settles_a_quiet_search() {
        let (result, out) = search_input_that_fails_later(&QUIET);
        assert!(matches!(result, Ok(true)));
        assert_eq!(out, b"");
    }

    #[test]
    fn quiet_reads_to_the_end_when_no_line_is_selected() {
        // `FailsLater` gives the line `a`, which the inverted search skips.
        let (result, out) = search_input_that_fails_later(&INVERT_QUIET);
        assert!(matches!(result, Err(Error::Read(_))));
        assert_eq!(out, b"");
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

        let matcher = matching("a");
        let options = || printer::Options {
            file_name: false,
            line_number: false,
        };

        let all = [
            &LINES,
            &COUNT,
            &FILE_NAME,
            &INVERT,
            &INVERT_COUNT,
            &INVERT_FILE_NAME,
        ];
        for search_options in all {
            let mut printer = Printer::new(NoColor::new(Vec::new()), options());
            let input = io::BufReader::new(Failing);
            let result = search(input, &matcher, search_options, &mut printer);
            assert!(matches!(result, Err(Error::Read(_))));

            let mut printer = Printer::new(NoColor::new(Failing), options());
            let result = search(&b"a\nb\n"[..], &matcher, search_options, &mut printer);
            assert!(matches!(result, Err(Error::Write(_))));
        }

        // A quiet search writes nothing, so only reading can fail.
        for search_options in [&QUIET, &INVERT_QUIET] {
            let mut printer = Printer::new(NoColor::new(Vec::new()), options());
            let input = io::BufReader::new(Failing);
            let result = search(input, &matcher, search_options, &mut printer);
            assert!(matches!(result, Err(Error::Read(_))));

            let mut printer = Printer::new(NoColor::new(Failing), options());
            let result = search(&b"a\nb\n"[..], &matcher, search_options, &mut printer);
            assert!(matches!(result, Ok(true)));
        }
    }
}
