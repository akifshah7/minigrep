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

/// What is done about binary input.
#[derive(Clone, Copy)]
pub enum Binary {
    /// It is searched. None of its lines is printed, and a line selected in
    /// it is reported as `Found::InBinary`.
    Report,
    /// It is passed over without a word: an input that is binary at its start
    /// is not searched at all, and one that turns binary later is searched
    /// only up to there.
    Skip,
}

pub struct Options {
    pub output: Output,
    /// Select the lines that do not match, in place of the ones that do.
    pub invert: bool,
    pub binary: Binary,
}

/// What a search came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// No line was selected.
    Nothing,
    /// At least one line was selected, and what `Options` asks for was
    /// printed.
    Selected,
    /// A line was selected that is not printed, because the input is binary
    /// there. The caller says so in its place. Lines selected before the
    /// input turned out to be binary have been printed.
    InBinary,
}

/// Searches `input` and prints what `options` asks for. The lines that match
/// `matcher` are the selected ones, unless `options` inverts that.
///
/// An input is binary from its first NUL byte on: in the first chunk read, if
/// that holds one, and otherwise from the first line that does. `Binary` says
/// what becomes of it.
pub fn search<R: BufRead, W: WriteColor>(
    mut input: R,
    matcher: &Matcher,
    options: &Options,
    printer: &mut Printer<W>,
) -> Result<Found, Error> {
    // Only printed lines can put the bytes of a binary input on a terminal,
    // so the other kinds of output take a binary input as any other, unless
    // it is to be passed over.
    let prints_lines = matches!(options.output, Output::Lines);
    let skips_binary = matches!(options.binary, Binary::Skip);
    let mut binary = false;
    if prints_lines || skips_binary {
        binary = has_nul(input.fill_buf().map_err(Error::Read)?);
        if binary && skips_binary {
            return Ok(Found::Nothing);
        }
    }
    let mut line = Vec::new();
    let mut number = 0u64;
    let mut selected = 0u64;
    loop {
        line.clear();
        if input.read_until(b'\n', &mut line).map_err(Error::Read)? == 0 {
            break;
        }
        number += 1;
        if prints_lines && !binary && has_nul(&line) {
            if skips_binary {
                break;
            }
            binary = true;
        }
        if matcher.is_match(strip_terminator(&line)) != options.invert {
            if binary {
                return Ok(Found::InBinary);
            }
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
    Ok(if selected > 0 {
        Found::Selected
    } else {
        Found::Nothing
    })
}

fn has_nul(bytes: &[u8]) -> bool {
    bytes.contains(&0)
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
        Options {
            output,
            invert,
            binary: Binary::Report,
        }
    }

    /// The same search of a file that was found under a folder.
    const fn skipping_binary(options: &Options) -> Options {
        Options {
            output: match options.output {
                Output::Lines => Output::Lines,
                Output::Count => Output::Count,
                Output::FileName => Output::FileName,
                Output::Quiet => Output::Quiet,
            },
            invert: options.invert,
            binary: Binary::Skip,
        }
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
        let found = search(input, &matcher, options, &mut printer).unwrap();
        assert_ne!(found, Found::InBinary);
        (found == Found::Selected, out.into_inner())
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

    /// Searches input that is read in chunks of `chunk` bytes. Gives the
    /// result and what was printed, with line numbers.
    fn search_in_chunks(
        pattern: &str,
        options: &Options,
        chunk: usize,
        input: &[u8],
    ) -> (Result<Found, Error>, Vec<u8>) {
        let matcher = matching(pattern);
        let printer_options = printer::Options {
            file_name: false,
            line_number: true,
        };
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, printer_options);
        printer.begin_file(Path::new("input.txt"));
        let input = io::BufReader::with_capacity(chunk, input);
        let result = search(input, &matcher, options, &mut printer);
        (result, out.into_inner())
    }

    /// Searches input that all comes in the first chunk.
    fn search_binary(pattern: &str, options: &Options, input: &[u8]) -> (Found, Vec<u8>) {
        let (result, out) = search_in_chunks(pattern, options, 1024, input);
        (result.unwrap(), out)
    }

    #[test]
    fn binary_input_with_a_selected_line_prints_no_line() {
        let inputs: [&[u8]; 4] = [
            b"foo\0bar\n",
            b"\0\nfoo\n",
            b"foo\nbar\n\0",
            b"\x7fELF\x02\x01\x01\0\0\0\0 foo \xff\xfe\x1b[31m",
        ];
        for input in inputs {
            let found = search_binary("foo", &LINES, input);
            assert_eq!(found, (Found::InBinary, Vec::new()), "{input:?}");
        }
    }

    #[test]
    fn nul_anywhere_in_the_first_chunk_makes_the_lines_before_it_binary_too() {
        let input = b"foo 1\nfoo 2\nbar\0\nfoo 4\n";
        assert_eq!(search_binary("foo", &LINES, input), (Found::InBinary, Vec::new()));
    }

    #[test]
    fn binary_input_with_no_selected_line_is_no_match() {
        assert_eq!(search_binary("x", &LINES, b"foo\0\nbar\n"), (Found::Nothing, Vec::new()));
        assert_eq!(search_binary("x", &LINES, b"\0"), (Found::Nothing, Vec::new()));
    }

    #[test]
    fn binary_input_with_invert_goes_by_the_lines_that_do_not_match() {
        let input = b"foo\0\nbar\n";
        assert_eq!(search_binary("foo", &INVERT, input), (Found::InBinary, Vec::new()));
        assert_eq!(search_binary("foo|bar", &INVERT, input), (Found::Nothing, Vec::new()));
    }

    #[test]
    fn input_is_text_until_the_first_nul_after_the_first_chunk() {
        // The first chunk is `foo 1\nba`, with no NUL in it.
        let input = b"foo 1\nbar\nfoo 3\nbar\0\nfoo 5\nfoo 6\n";
        let (result, out) = search_in_chunks("foo", &LINES, 8, input);
        assert_eq!(result.unwrap(), Found::InBinary);
        assert_eq!(out, b"1:foo 1\n3:foo 3\n");
    }

    #[test]
    fn line_that_holds_a_nul_is_never_printed() {
        let input = b"foo 1\nbar\nfoo\0 3\nfoo 4\n";
        let (result, out) = search_in_chunks("foo", &LINES, 8, input);
        assert_eq!(result.unwrap(), Found::InBinary);
        assert_eq!(out, b"1:foo 1\n");

        let (result, out) = search_in_chunks("bar", &LINES, 8, input);
        assert_eq!(result.unwrap(), Found::Selected);
        assert_eq!(out, b"2:bar\n");
    }

    #[test]
    fn binary_input_is_not_read_past_its_first_selected_line() {
        let matcher = matching("a");
        let printer_options = printer::Options {
            file_name: false,
            line_number: false,
        };
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, printer_options);
        let input = io::BufReader::new(NulThenFailsLater(FailsLater(false)));
        let result = search(input, &matcher, &INVERT, &mut printer);
        assert!(matches!(result, Ok(Found::InBinary)));
        assert_eq!(out.into_inner(), b"");
    }

    #[test]
    fn count_file_name_and_quiet_take_binary_input_as_any_other() {
        let input = b"foo\0\nbar\nfoo \0\0\n";
        let found = |options| search_binary("foo", options, input);
        assert_eq!(found(&COUNT), (Found::Selected, b"2\n".to_vec()));
        assert_eq!(found(&INVERT_COUNT), (Found::Selected, b"1\n".to_vec()));
        assert_eq!(found(&FILE_NAME), (Found::Selected, b"input.txt\n".to_vec()));
        assert_eq!(found(&QUIET), (Found::Selected, Vec::new()));
        let none = |options| search_binary("x", options, input);
        assert_eq!(none(&COUNT), (Found::Nothing, b"0\n".to_vec()));
        assert_eq!(none(&FILE_NAME), (Found::Nothing, Vec::new()));
        assert_eq!(none(&QUIET), (Found::Nothing, Vec::new()));
    }

    #[test]
    fn skipped_binary_input_is_not_searched_and_prints_nothing_in_any_mode() {
        let input = b"foo 1\nbar\0\nfoo 3\n";
        let all = [
            &LINES,
            &COUNT,
            &FILE_NAME,
            &QUIET,
            &INVERT,
            &INVERT_COUNT,
            &INVERT_FILE_NAME,
            &INVERT_QUIET,
        ];
        for options in all {
            let found = search_binary("foo", &skipping_binary(options), input);
            assert_eq!(found, (Found::Nothing, Vec::new()));
        }
    }

    #[test]
    fn skipped_binary_input_is_not_read_past_its_first_chunk() {
        // The pattern matches no line, so only passing over the input can
        // end the search before the read that fails.
        let matcher = matching("x");
        for options in [&LINES, &COUNT, &FILE_NAME, &QUIET] {
            let printer_options = printer::Options {
                file_name: false,
                line_number: false,
            };
            let mut out = NoColor::new(Vec::new());
            let mut printer = Printer::new(&mut out, printer_options);
            let input = io::BufReader::new(NulThenFailsLater(FailsLater(false)));
            let result = search(input, &matcher, &skipping_binary(options), &mut printer);
            assert!(matches!(result, Ok(Found::Nothing)));
            assert_eq!(out.into_inner(), b"");
        }
    }

    #[test]
    fn skipped_input_that_turns_binary_later_is_searched_up_to_there() {
        // The first chunk is `foo 1\nba`, with no NUL in it.
        let input = b"foo 1\nbar\nfoo 3\nbar\0\nfoo 5\nfoo 6\n";
        let skipping = skipping_binary(&LINES);
        let (result, out) = search_in_chunks("foo", &skipping, 8, input);
        assert_eq!(result.unwrap(), Found::Selected);
        assert_eq!(out, b"1:foo 1\n3:foo 3\n");

        // Nothing selected before it turns binary: no match, and no word.
        let (result, out) = search_in_chunks("foo 5", &skipping, 8, input);
        assert_eq!(result.unwrap(), Found::Nothing);
        assert_eq!(out, b"");

        // The line that holds the NUL is not printed either.
        let (result, out) = search_in_chunks("bar", &skipping, 8, input);
        assert_eq!(result.unwrap(), Found::Selected);
        assert_eq!(out, b"2:bar\n");
    }

    #[test]
    fn skipping_binary_input_leaves_text_as_it_is() {
        let input = b"foo 1\nbar \xff\nfoo 3";
        let found = |options| search_binary("foo", &skipping_binary(options), input);
        assert_eq!(found(&LINES), (Found::Selected, b"1:foo 1\n3:foo 3\n".to_vec()));
        assert_eq!(found(&INVERT), (Found::Selected, b"2:bar \xff\n".to_vec()));
        assert_eq!(found(&COUNT), (Found::Selected, b"2\n".to_vec()));
        assert_eq!(found(&FILE_NAME), (Found::Selected, b"input.txt\n".to_vec()));
        assert_eq!(found(&QUIET), (Found::Selected, Vec::new()));
    }

    #[test]
    fn bytes_that_are_not_text_make_no_input_binary_without_a_nul() {
        let input = b"\x01\x02 foo \x1b[0m \xff\xfe\x80\n";
        let (found, out) = search_binary("foo", &LINES, input);
        assert_eq!(found, Found::Selected);
        assert_eq!(out, [b"1:", &input[..]].concat());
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

    /// Input that gives a line of one NUL, then fails.
    struct NulThenFailsLater(FailsLater);
    impl io::Read for NulThenFailsLater {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let read = self.0.read(buf)?;
            buf[0] = 0;
            Ok(read)
        }
    }

    /// Searches `FailsLater` for `a`. Gives the result and what was printed.
    fn search_input_that_fails_later(options: &Options) -> (Result<Found, Error>, Vec<u8>) {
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
        assert!(matches!(result, Ok(Found::Selected)));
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
        assert!(matches!(result, Ok(Found::Selected)));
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
            assert!(matches!(result, Ok(Found::Selected)));
        }
    }
}
