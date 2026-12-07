//! Line handling: reading bytes, splitting lines and selecting the ones to print.

use std::collections::VecDeque;
use std::io::{self, BufRead};
use std::mem;
use std::ops::Range;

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

/// How many of the lines around a selected line are printed with it. They are
/// the context lines. Only `Output::Lines` has any.
#[derive(Clone, Copy)]
pub struct Context {
    /// The lines before a selected line.
    pub before: usize,
    /// The lines after a selected line.
    pub after: usize,
}

pub struct Options {
    pub output: Output,
    /// Select the lines that do not match, in place of the ones that do.
    pub invert: bool,
    pub binary: Binary,
    pub context: Context,
    /// Stop reading the input once this many lines have been selected. The
    /// context lines after the last of them are still read and printed.
    /// `u64::MAX` is no limit.
    pub max_count: u64,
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
///
/// A line is printed once, in its place, however many selected lines it is
/// near: as a selected line if it is one, and as a context line otherwise.
/// The printer is handed the parts of it that match as well, if it has a
/// use for them.
///
/// Where the matcher can tell that the lines ahead do not match, they are
/// passed over without being read one by one. What is printed is the same.
///
/// Once `max_count` lines have been selected, no line is looked at again to
/// see whether it is selected. The lines after the last selected line are
/// context lines whatever is on them, and the input is read no further than
/// the last of them.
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
    let context = if prints_lines {
        options.context
    } else {
        Context { before: 0, after: 0 }
    };
    let mut line = Vec::new();
    let mut number = 0u64;
    let mut selected = 0u64;
    // The lines just before the current one that have not been printed,
    // oldest first: no more than `context.before`, and none while lines are
    // still being printed after a selected line.
    let mut before: VecDeque<Vec<u8>> = VecDeque::new();
    // Buffers to read a line into, so that a line can be kept without
    // copying it.
    let mut spare: Vec<Vec<u8>> = Vec::new();
    // How many of the lines from here on are printed for coming after a
    // selected line.
    let mut after = 0usize;
    let mut lines = Lines {
        wants_parts: printer.wants_parts(),
        printer,
        matcher,
        invert: options.invert,
        parts: Vec::new(),
    };
    // Lines that do not match are passed over in blocks, without being read
    // one by one. With `invert` they are the selected lines, and each is
    // read.
    let passes_over_blocks = matcher.searches_blocks() && !options.invert;
    let mut pace = Pace::new();
    let mut at_max_count = options.max_count == 0;
    while !at_max_count {
        // The lines after a selected line are printed, so they are read too.
        if passes_over_blocks && after == 0 && pace.wait == 0 {
            let buffer = match input.fill_buf() {
                Ok(buffer) => buffer,
                Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
                Err(err) => return Err(Error::Read(err)),
            };
            // Asking again at the end of the input would ask a terminal for
            // more.
            if buffer.is_empty() {
                break;
            }
            let block = whole_lines(buffer);
            // A block that would take longer to search than to read is
            // left as it is, and its lines are read.
            if matcher.is_slow_in(block) {
                pace.rest();
            } else {
                let clear = matcher.lines_without_match(block);
                // The line after the clear ones may be selected, and the lines
                // before it are then printed with it. So the last of the clear
                // lines are not passed over: they are read, which holds them.
                let (passed, kept) = last_lines(&block[..clear], context.before);
                let lines_passed = count_newlines(&block[..passed]);
                pace.set(clear < block.len(), lines_passed, kept);
                if passed > 0 {
                    number += lines_passed;
                    if prints_lines && !binary && has_nul(&block[..passed]) {
                        if skips_binary {
                            break;
                        }
                        binary = true;
                    }
                    // The lines held are no longer the ones just before the
                    // line read next.
                    spare.extend(before.drain(..));
                }
                input.consume(passed);
                if pace.wait == 0 {
                    continue;
                }
            }
        }
        pace.wait = pace.wait.saturating_sub(1);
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
                Output::Lines => {
                    let first = number - before.len() as u64;
                    for (earlier, kept) in (first..).zip(&before) {
                        lines.context(earlier, kept).map_err(Error::Write)?;
                    }
                    spare.extend(before.drain(..));
                    lines.selected(number, &line).map_err(Error::Write)?;
                    after = context.after;
                }
                Output::Count => {}
                // One selected line is enough for these two, so the rest of
                // the input is not read.
                Output::FileName => {
                    lines.printer.file_name_only().map_err(Error::Write)?;
                    break;
                }
                Output::Quiet => break,
            }
            at_max_count = selected == options.max_count;
        } else if !binary {
            // A line of binary input is no more printed as context than as a
            // selected line.
            if after > 0 {
                lines.context(number, &line).map_err(Error::Write)?;
                after -= 1;
            } else if context.before > 0 {
                let mut kept = if before.len() == context.before {
                    before.pop_front().unwrap_or_default()
                } else {
                    spare.pop().unwrap_or_default()
                };
                mem::swap(&mut kept, &mut line);
                before.push_back(kept);
            }
        }
    }
    // Only reaching `max_count` leaves lines to print after the last
    // selected line. At the end of the input there are none, and reading on
    // would ask a terminal for more.
    while at_max_count && after > 0 {
        line.clear();
        if input.read_until(b'\n', &mut line).map_err(Error::Read)? == 0 {
            break;
        }
        number += 1;
        // No line was selected in binary input, so the input is text up to
        // here.
        if has_nul(&line) {
            break;
        }
        lines.context(number, &line).map_err(Error::Write)?;
        after -= 1;
    }
    if let Output::Count = options.output {
        lines.printer.count(selected).map_err(Error::Write)?;
    }
    Ok(if selected > 0 {
        Found::Selected
    } else {
        Found::Nothing
    })
}

/// Hands the lines of an input to the printer, with the parts of them that
/// match if the printer wants those.
struct Lines<'a, W> {
    printer: &'a mut Printer<W>,
    matcher: &'a Matcher,
    invert: bool,
    wants_parts: bool,
    /// Where the parts of the line being printed are put.
    parts: Vec<Range<usize>>,
}

impl<W: WriteColor> Lines<'_, W> {
    fn selected(&mut self, number: u64, line: &[u8]) -> io::Result<()> {
        // With `invert` a selected line is one that does not match, and has
        // no part that does.
        self.find_parts(line, !self.invert);
        self.printer.selected(number, line, &self.parts)
    }

    fn context(&mut self, number: u64, line: &[u8]) -> io::Result<()> {
        // A context line is one that is not selected, so it matches only
        // with `invert`. A line after the last one that `max_count` allows
        // is taken the same way, whatever is on it.
        self.find_parts(line, self.invert);
        self.printer.context(number, line, &self.parts)
    }

    /// Fills `parts` for a line that matches or does not. The parts are
    /// places in the line without its `\n`, so in the line too.
    fn find_parts(&mut self, line: &[u8], matches: bool) {
        if self.wants_parts && matches {
            self.matcher.find_parts(strip_terminator(line), &mut self.parts);
        } else {
            self.parts.clear();
        }
    }
}

/// When the lines ahead are next looked through as one block. A block tells
/// which lines cannot match without their being read one by one, which pays
/// where few lines match. It costs a search of the block each time, so where
/// too little comes of it the search waits longer and longer before the next
/// one. That keeps the cost in step with the gain, whatever the pattern and
/// the input.
struct Pace {
    /// How many lines are read one by one before the next block.
    wait: usize,
    /// How many lines more than it must the search waits after the next
    /// block that gains too little. It doubles with each such block and
    /// halves with each block that is worth it.
    penalty: usize,
    /// How many lines are read one by one after the next block that is not
    /// searched. It doubles with each such block and starts again with a
    /// block that is searched.
    rest: usize,
}

impl Pace {
    /// The fewest lines that a block has to pass over to be worth its
    /// search. Passing over fewer costs about what reading them does.
    const WORTH: u64 = 4;

    /// How many lines are read one by one after a block that was not
    /// searched, when the block before it was.
    const REST: usize = 16;

    fn new() -> Self {
        Pace {
            wait: 0,
            penalty: 0,
            rest: Self::REST,
        }
    }

    /// Takes in a block that was not searched, because that would have
    /// taken longer than reading its lines. They are read, enough of them
    /// to make up for having looked at the block, and twice as many after
    /// each such block in a row.
    fn rest(&mut self) {
        self.wait = self.rest;
        self.rest = self.rest.saturating_mul(2);
    }

    /// Takes in what came of a block: whether it holds a line that may
    /// match, how many lines before that one were passed over and how many
    /// more were `kept` to be read.
    fn set(&mut self, may_match: bool, lines_passed: u64, kept: usize) {
        self.rest = Self::REST;
        // The lines kept are read, and so is the line that may match.
        self.wait = kept.saturating_add(usize::from(may_match));
        if lines_passed < Self::WORTH {
            // As where line after line matches. Each such block in a row
            // doubles the wait for the next.
            self.wait = self.wait.saturating_add(self.penalty);
            self.penalty = self.penalty.saturating_mul(2).saturating_add(1);
        } else {
            // One block that is worth it can be luck, where most are not.
            self.penalty /= 2;
        }
        // A block that passed over nothing leaves the search where it was,
        // as one does that holds no whole line. Reading a line moves it on.
        if lines_passed == 0 {
            self.wait = self.wait.max(1);
        }
    }
}

/// The whole lines at the start of `buffer`: all of it up to its last `\n`.
fn whole_lines(buffer: &[u8]) -> &[u8] {
    let last = buffer.iter().rposition(|&byte| byte == b'\n');
    &buffer[..last.map_or(0, |last| last + 1)]
}

/// Where the last `count` lines of `lines` start, and how many they are:
/// fewer than `count` if `lines` holds fewer. `lines` is whole lines.
fn last_lines(lines: &[u8], count: usize) -> (usize, usize) {
    let mut start = lines.len();
    let mut found = 0;
    while found < count && start > 0 {
        let newline = lines[..start - 1].iter().rposition(|&byte| byte == b'\n');
        start = newline.map_or(0, |newline| newline + 1);
        found += 1;
    }
    (start, found)
}

/// The number of `\n` in `bytes`.
fn count_newlines(bytes: &[u8]) -> u64 {
    // The count of a piece this short fits in a byte, and that lets the
    // compiler count many bytes in one step.
    let count = |piece: &[u8]| -> u8 { piece.iter().map(|&byte| u8::from(byte == b'\n')).sum() };
    bytes.chunks(128).map(|piece| u64::from(count(piece))).sum()
}

fn has_nul(bytes: &[u8]) -> bool {
    // The least byte of a piece is worked out many bytes in one step, which
    // a search that stops at the first NUL is not.
    let least = |piece: &[u8]| piece.iter().fold(u8::MAX, |least, &byte| least.min(byte));
    bytes.chunks(256).any(|piece| least(piece) == 0)
}

/// The line without its `\n`, so that `$` matches before it. As in grep, a
/// `\r` is part of the text wherever it stands, also before the `\n`: `$`
/// does not match before `\r\n`.
fn strip_terminator(line: &[u8]) -> &[u8] {
    line.strip_suffix(b"\n").unwrap_or(line)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{matcher, printer};
    use std::path::Path;
    use termcolor::NoColor;

    const fn options(output: Output, invert: bool) -> Options {
        with_context(output, invert, 0, 0)
    }

    const fn with_context(output: Output, invert: bool, before: usize, after: usize) -> Options {
        Options {
            output,
            invert,
            binary: Binary::Report,
            context: Context { before, after },
            max_count: u64::MAX,
        }
    }

    /// The same search, stopped after this many selected lines.
    const fn max_count(max_count: u64, options: Options) -> Options {
        Options {
            max_count,
            ..options
        }
    }

    /// A search that prints lines, with this many lines of context.
    const fn lines(before: usize, after: usize) -> Options {
        with_context(Output::Lines, false, before, after)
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
            context: options.context,
            max_count: options.max_count,
        }
    }

    fn matching(pattern: &str) -> Matcher {
        let options = matcher::Options {
            ignore_case: false,
            fixed_strings: false,
            word_regexp: false,
            line_regexp: false,
        };
        matcher::build(&[pattern.as_bytes()], &options).unwrap()
    }

    fn matching_whole_words(pattern: &str) -> Matcher {
        let options = matcher::Options {
            ignore_case: false,
            fixed_strings: false,
            word_regexp: true,
            line_regexp: false,
        };
        matcher::build(&[pattern.as_bytes()], &options).unwrap()
    }

    fn matching_whole_lines(pattern: &str) -> Matcher {
        let options = matcher::Options {
            ignore_case: false,
            fixed_strings: false,
            word_regexp: false,
            line_regexp: true,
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
            group_separator: false,
            only_matching: false,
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
        let (_, out) = run("^$", true, b"a\n\nb\n");
        assert_eq!(out, b"2:\n");
    }

    #[test]
    fn a_line_of_only_a_carriage_return_is_not_empty() {
        let (_, out) = run("^$", true, b"a\n\n\r\nb\n");
        assert_eq!(out, b"2:\n");
        let (_, out) = run("^.$", true, b"a\n\n\r\nb\n");
        assert_eq!(out, b"1:a\n3:\r\n4:b\n");
    }

    #[test]
    fn last_line_without_newline() {
        let (matched, out) = run("b$", true, b"a\nb");
        assert!(matched);
        assert_eq!(out, b"2:b\n");
    }

    #[test]
    fn a_carriage_return_before_the_newline_is_part_of_the_line() {
        let input = b"foo\r\nbar\r\nfoo\n";
        let (_, out) = run("^foo$", false, input);
        assert_eq!(out, b"foo\n");
        let (_, out) = run("^foo\r$", false, input);
        assert_eq!(out, b"foo\r\n");
        let (_, out) = run("^foo.$", false, input);
        assert_eq!(out, b"foo\r\n");
        let (_, out) = run("^foo", false, input);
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
        let (_, out) = run("^a.*c$", true, b"abc\nxabc\nabcx\nab\nc\nac\r\nac");
        assert_eq!(out, b"1:abc\n7:ac\n");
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
            group_separator: false,
            only_matching: false,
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
            group_separator: false,
            only_matching: false,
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
                group_separator: false,
                only_matching: false,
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
        assert_eq!(count("a", b"a\r\nb\na"), (true, b"2\n".to_vec()));
        // The `\r` is part of its line, so only the last line ends in `a`.
        assert_eq!(count("a$", b"a\r\nb\na"), (true, b"1\n".to_vec()));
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
            group_separator: false,
            only_matching: false,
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
    fn invert_takes_a_carriage_return_before_the_newline_as_part_of_the_line() {
        let (_, out) = invert("^foo$", b"foo\r\nfood\r\nfoo\nfoo");
        assert_eq!(out, b"1:foo\r\n2:food\r\n");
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

    /// Searches for `fish` with context lines. Gives what was printed, with
    /// line numbers and the `--` between groups.
    fn context(options: &Options, input: &[u8]) -> Vec<u8> {
        let (found, out) = context_in_chunks(options, 1024, input);
        assert_eq!(found, Found::Selected);
        out
    }

    /// The same for input that is read in chunks of `chunk` bytes, with what
    /// the search came to.
    fn context_in_chunks(options: &Options, chunk: usize, input: &[u8]) -> (Found, Vec<u8>) {
        printed(false, options, chunk, input)
    }

    /// Searches for `fish` in input that is read in chunks of `chunk` bytes.
    /// Gives what the search came to and what was printed, with line numbers
    /// and the `--` between groups: the lines, or only the parts of them
    /// that match.
    fn printed(
        only_matching: bool,
        options: &Options,
        chunk: usize,
        input: &[u8],
    ) -> (Found, Vec<u8>) {
        let matcher = matching("fish");
        let printer_options = printer::Options {
            file_name: false,
            line_number: true,
            group_separator: true,
            only_matching,
        };
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, printer_options);
        printer.begin_file(Path::new("input.txt"));
        let input = io::BufReader::with_capacity(chunk, input);
        let found = search(input, &matcher, options, &mut printer).unwrap();
        (found, out.into_inner())
    }

    /// Ten lines, with `fish` on the fourth and the eighth.
    const TEN: &[u8] = b"a\nb\nc\nfish 4\ne\nf\ng\nfish 8\ni\nj\n";

    #[test]
    fn after_context_prints_the_lines_after_a_selected_line() {
        assert_eq!(context(&lines(0, 1), TEN), b"4:fish 4\n5-e\n--\n8:fish 8\n9-i\n");
        assert_eq!(
            context(&lines(0, 2), TEN),
            b"4:fish 4\n5-e\n6-f\n--\n8:fish 8\n9-i\n10-j\n"
        );
    }

    #[test]
    fn before_context_prints_the_lines_before_a_selected_line() {
        assert_eq!(context(&lines(1, 0), TEN), b"3-c\n4:fish 4\n--\n7-g\n8:fish 8\n");
        assert_eq!(
            context(&lines(2, 0), TEN),
            b"2-b\n3-c\n4:fish 4\n--\n6-f\n7-g\n8:fish 8\n"
        );
    }

    #[test]
    fn before_and_after_context_can_differ() {
        assert_eq!(
            context(&lines(2, 1), TEN),
            b"2-b\n3-c\n4:fish 4\n5-e\n6-f\n7-g\n8:fish 8\n9-i\n"
        );
        assert_eq!(
            context(&lines(1, 0), b"a\nfish 2\nc\nd\ne\nfish 6\n"),
            b"1-a\n2:fish 2\n--\n5-e\n6:fish 6\n"
        );
    }

    #[test]
    fn no_context_prints_only_the_selected_lines() {
        assert_eq!(context(&lines(0, 0), TEN), b"4:fish 4\n--\n8:fish 8\n");
    }

    #[test]
    fn context_stops_at_the_start_and_at_the_end_of_the_input() {
        let input = b"fish 1\nb\nc\nd\ne\nf\ng\nfish 8\n";
        assert_eq!(
            context(&lines(3, 3), input),
            b"1:fish 1\n2-b\n3-c\n4-d\n5-e\n6-f\n7-g\n8:fish 8\n"
        );
        assert_eq!(context(&lines(2, 2), b"a\nfish 2\nc\n"), b"1-a\n2:fish 2\n3-c\n");
        assert_eq!(context(&lines(2, 2), b"fish 1\n"), b"1:fish 1\n");
        assert_eq!(context(&lines(2, 2), b"fish 1"), b"1:fish 1\n");
    }

    #[test]
    fn groups_that_touch_are_one_group() {
        // The line after the first selected line is the line before the one
        // before the second.
        let input = b"fish 1\nb\nc\nfish 4\ne\nf\ng\nh\nfish 9\n";
        assert_eq!(
            context(&lines(1, 1), input),
            b"1:fish 1\n2-b\n3-c\n4:fish 4\n5-e\n--\n8-h\n9:fish 9\n"
        );
    }

    #[test]
    fn line_in_the_context_of_two_selected_lines_is_printed_once() {
        let input = b"a\nfish 2\nc\nfish 4\ne\n";
        assert_eq!(
            context(&lines(2, 2), input),
            b"1-a\n2:fish 2\n3-c\n4:fish 4\n5-e\n"
        );
        assert_eq!(context(&lines(0, 3), input), b"2:fish 2\n3-c\n4:fish 4\n5-e\n");
        assert_eq!(context(&lines(3, 0), input), b"1-a\n2:fish 2\n3-c\n4:fish 4\n");
    }

    #[test]
    fn selected_line_in_the_context_of_another_is_printed_as_selected() {
        let input = b"fish 1\nfish 2\nc\nd\nfish 5\nfish 6\ng\nh\ni\n";
        assert_eq!(
            context(&lines(1, 1), input),
            b"1:fish 1\n2:fish 2\n3-c\n4-d\n5:fish 5\n6:fish 6\n7-g\n"
        );
    }

    #[test]
    fn after_context_is_counted_from_the_last_selected_line() {
        let input = b"fish 1\nb\nfish 3\nd\ne\nf\n";
        assert_eq!(
            context(&lines(0, 2), input),
            b"1:fish 1\n2-b\n3:fish 3\n4-d\n5-e\n"
        );
    }

    #[test]
    fn before_context_is_the_lines_just_before_however_many_came_earlier() {
        let mut input = b"line\n".repeat(500);
        input.extend_from_slice(b"fish\n");
        assert_eq!(
            context(&lines(3, 0), &input),
            b"498-line\n499-line\n500-line\n501:fish\n"
        );
    }

    #[test]
    fn context_can_be_more_lines_than_the_input_has() {
        let all = b"1-a\n2-b\n3-c\n4:fish 4\n5-e\n6-f\n7-g\n8:fish 8\n9-i\n10-j\n";
        assert_eq!(context(&lines(100, 100), TEN), all);
        assert_eq!(context(&lines(usize::MAX, usize::MAX), TEN), all);
    }

    #[test]
    fn context_lines_keep_their_bytes_and_line_endings() {
        let input = b"\xff a\r\nfish 2\n\n\r\nlast";
        assert_eq!(
            context(&lines(1, 3), input),
            b"1-\xff a\r\n2:fish 2\n3-\n4-\r\n5-last\n"
        );
    }

    #[test]
    fn context_with_invert_is_the_lines_that_match() {
        let around = |before, after| with_context(Output::Lines, true, before, after);
        let input = b"fish 1\nfish 2\nc\nfish 4\nfish 5\nfish 6\ng\n";
        assert_eq!(
            context(&around(1, 1), input),
            b"2-fish 2\n3:c\n4-fish 4\n--\n6-fish 6\n7:g\n"
        );
    }

    #[test]
    fn context_changes_nothing_when_no_lines_are_printed() {
        let found = |output| {
            let options = with_context(output, false, 2, 2);
            context_in_chunks(&options, 1024, TEN)
        };
        assert_eq!(found(Output::Count), (Found::Selected, b"2\n".to_vec()));
        assert_eq!(found(Output::FileName), (Found::Selected, b"input.txt\n".to_vec()));
        assert_eq!(found(Output::Quiet), (Found::Selected, Vec::new()));
    }

    #[test]
    fn context_prints_nothing_when_no_line_is_selected() {
        let found = context_in_chunks(&lines(2, 2), 1024, b"a\nb\nc\n");
        assert_eq!(found, (Found::Nothing, Vec::new()));
    }

    #[test]
    fn line_that_holds_a_nul_is_not_printed_as_context_either() {
        // The first chunk is `fish 1\nb`, with no NUL in it.
        let input = b"fish 1\nb\nc\0\nd\ne\n";
        let found = context_in_chunks(&lines(0, 3), 8, input);
        assert_eq!(found, (Found::Selected, b"1:fish 1\n2-b\n".to_vec()));
        let found = context_in_chunks(&skipping_binary(&lines(0, 3)), 8, input);
        assert_eq!(found, (Found::Selected, b"1:fish 1\n2-b\n".to_vec()));
    }

    #[test]
    fn lines_before_a_selected_line_in_binary_input_are_not_printed() {
        // The first chunk is `a\nb\nc\nd\n`, with no NUL in it.
        let input = b"a\nb\nc\nd\nfish\0 5\nf\n";
        let found = context_in_chunks(&lines(2, 0), 8, input);
        assert_eq!(found, (Found::InBinary, Vec::new()));
        let found = context_in_chunks(&skipping_binary(&lines(2, 0)), 8, input);
        assert_eq!(found, (Found::Nothing, Vec::new()));

        let input = b"a\nb\nc\nd\ne\0\nfish 6\ng\n";
        let found = context_in_chunks(&lines(2, 2), 8, input);
        assert_eq!(found, (Found::InBinary, Vec::new()));
    }

    #[test]
    fn binary_input_has_no_context_lines() {
        let input = b"a\nfish 2\nc\n\0\n";
        let found = context_in_chunks(&lines(1, 1), 1024, input);
        assert_eq!(found, (Found::InBinary, Vec::new()));
    }

    /// Searches for `fish`, printing only the parts that match, with line
    /// numbers and the `--` between groups.
    fn parts(options: Options, input: &[u8]) -> (Found, Vec<u8>) {
        printed(true, &options, 1024, input)
    }

    #[test]
    fn only_matching_prints_each_part_that_matches_on_a_line_of_its_own() {
        let input = b"one fish, two fish\nbirds\nred fish\n";
        let found = parts(lines(0, 0), input);
        assert_eq!(found, (Found::Selected, b"1:fish\n1:fish\n--\n3:fish\n".to_vec()));
    }

    #[test]
    fn only_matching_ends_each_part_with_a_newline_whatever_ends_its_line() {
        let input = b"a fish\r\nfish\nfish, fish\r\nfish";
        let found = parts(lines(0, 0), input);
        assert_eq!(found.1, b"1:fish\n2:fish\n3:fish\n3:fish\n4:fish\n");
    }

    #[test]
    fn only_matching_prints_nothing_for_a_line_selected_by_an_empty_match() {
        let matcher = matching("x*");
        let printer_options = printer::Options {
            file_name: false,
            line_number: true,
            group_separator: false,
            only_matching: true,
        };
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, printer_options);
        let options = lines(0, 0);
        let found = search(&b"fish\nxx ax\n\n"[..], &matcher, &options, &mut printer);
        assert_eq!(found.unwrap(), Found::Selected);
        assert_eq!(out.into_inner(), b"2:xx\n2:x\n");
    }

    #[test]
    fn only_matching_with_invert_prints_nothing_and_still_selects() {
        let inverted = with_context(Output::Lines, true, 0, 0);
        let found = parts(inverted, b"one fish\nbirds\n");
        assert_eq!(found, (Found::Selected, Vec::new()));
        let inverted = with_context(Output::Lines, true, 0, 0);
        let found = parts(inverted, b"one fish\nred fish\n");
        assert_eq!(found, (Found::Nothing, Vec::new()));
    }

    #[test]
    fn only_matching_changes_nothing_when_no_lines_are_printed() {
        let input = b"one fish, two fish\nbirds\n";
        let found = |output| parts(with_context(output, false, 0, 0), input);
        assert_eq!(found(Output::Count), (Found::Selected, b"1\n".to_vec()));
        assert_eq!(found(Output::FileName), (Found::Selected, b"input.txt\n".to_vec()));
        assert_eq!(found(Output::Quiet), (Found::Selected, Vec::new()));
    }

    #[test]
    fn only_matching_with_context_prints_no_context_line_and_keeps_the_separators() {
        // The groups are the ones that context makes: lines 3 to 5 and 7 to
        // 10, with `fish` on lines 4, 8 and 9.
        let input = b"a\nb\nc\nfish 4\ne\nf\ng\nfish 8\nfish 9 fish\nj\nk\n";
        let found = parts(lines(1, 1), input);
        assert_eq!(found.1, b"4:fish\n--\n8:fish\n9:fish\n9:fish\n");
        // Without context every selected line that does not follow on the
        // last is a group.
        let found = parts(lines(0, 0), input);
        assert_eq!(found.1, b"4:fish\n--\n8:fish\n9:fish\n9:fish\n");
        // Lines 2 to 10 are one group.
        let found = parts(lines(2, 2), input);
        assert_eq!(found.1, b"4:fish\n8:fish\n9:fish\n9:fish\n");
    }

    #[test]
    fn only_matching_with_invert_and_context_prints_the_parts_of_the_context_lines() {
        // The selected lines are the ones without `fish`, so the lines
        // around them are ones with it.
        let input = b"fish 1\nfish 2 fish\nc\nfish 4\nfish 5\nfish 6\ng\n";
        let inverted = with_context(Output::Lines, true, 1, 1);
        let found = parts(inverted, input);
        assert_eq!(
            found,
            (Found::Selected, b"2-fish\n2-fish\n4-fish\n--\n6-fish\n".to_vec())
        );
    }

    #[test]
    fn only_matching_prints_no_part_of_a_binary_line() {
        let found = parts(lines(0, 0), b"one fish\nfish \0\n");
        assert_eq!(found, (Found::InBinary, Vec::new()));
        // The first chunk is `one fish`, with no NUL in it.
        let found = printed(true, &lines(0, 1), 8, b"one fish\nfish \0\n");
        assert_eq!(found, (Found::InBinary, b"1:fish\n".to_vec()));
    }

    /// Searches for `fish` with a limit, with line numbers and the `--`
    /// between groups.
    fn up_to(max: u64, options: Options, input: &[u8]) -> (Found, Vec<u8>) {
        context_in_chunks(&max_count(max, options), 1024, input)
    }

    /// The same for input that fails once `input` has been read to its end,
    /// so that the search has to stop by itself. Read a byte at a time,
    /// nothing is read ahead of the line the search is at.
    fn up_to_and_no_further(
        max: u64,
        options: Options,
        input: &[u8],
    ) -> (Result<Found, Error>, Vec<u8>) {
        use std::io::Read;

        let matcher = matching("fish");
        let printer_options = printer::Options {
            file_name: false,
            line_number: true,
            group_separator: true,
            only_matching: false,
        };
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, printer_options);
        printer.begin_file(Path::new("input.txt"));
        let input = io::BufReader::with_capacity(1, input.chain(FailsLater(true)));
        let result = search(input, &matcher, &max_count(max, options), &mut printer);
        (result, out.into_inner())
    }

    /// `fish` on lines 2, 5, 6 and 9 of ten.
    const FOUR_FISH: &[u8] = b"a\nfish 2\nc\nd\nfish 5\nfish 6\ng\nh\nfish 9\nj\n";

    #[test]
    fn max_count_stops_the_search_after_that_many_selected_lines() {
        let found = up_to(1, lines(0, 0), FOUR_FISH);
        assert_eq!(found, (Found::Selected, b"2:fish 2\n".to_vec()));
        let found = up_to(3, lines(0, 0), FOUR_FISH);
        assert_eq!(found.1, b"2:fish 2\n--\n5:fish 5\n6:fish 6\n");
    }

    #[test]
    fn max_count_above_the_number_of_selected_lines_changes_nothing() {
        let all = b"2:fish 2\n--\n5:fish 5\n6:fish 6\n--\n9:fish 9\n";
        assert_eq!(up_to(4, lines(0, 0), FOUR_FISH).1, all);
        assert_eq!(up_to(5, lines(0, 0), FOUR_FISH).1, all);
        assert_eq!(up_to(u64::MAX, lines(0, 0), FOUR_FISH).1, all);
        let found = up_to(1, lines(0, 0), b"a\nb\n");
        assert_eq!(found, (Found::Nothing, Vec::new()));
    }

    #[test]
    fn input_is_not_read_past_the_last_line_that_max_count_allows() {
        // The line after the second `fish` is never asked for.
        let (result, out) = up_to_and_no_further(2, lines(0, 0), b"a\nfish 2\nc\nfish 4\n");
        assert_eq!(result.unwrap(), Found::Selected);
        assert_eq!(out, b"2:fish 2\n--\n4:fish 4\n");
        // One more selected line, and the input has to be read on.
        let (result, _) = up_to_and_no_further(3, lines(0, 0), b"a\nfish 2\nc\nfish 4\n");
        assert!(matches!(result, Err(Error::Read(_))));
    }

    #[test]
    fn max_count_caps_the_count() {
        let count = |max| up_to(max, with_context(Output::Count, false, 0, 0), FOUR_FISH);
        assert_eq!(count(1), (Found::Selected, b"1\n".to_vec()));
        assert_eq!(count(3), (Found::Selected, b"3\n".to_vec()));
        assert_eq!(count(4), (Found::Selected, b"4\n".to_vec()));
        assert_eq!(count(9), (Found::Selected, b"4\n".to_vec()));
        // The count is known without the rest of the input.
        let options = with_context(Output::Count, false, 0, 0);
        let (result, out) = up_to_and_no_further(1, options, b"fish 1\n");
        assert_eq!(result.unwrap(), Found::Selected);
        assert_eq!(out, b"1\n");
    }

    #[test]
    fn max_count_of_no_lines_selects_nothing() {
        let count = with_context(Output::Count, false, 0, 0);
        let (result, out) = up_to_and_no_further(0, count, b"");
        assert_eq!(result.unwrap(), Found::Nothing);
        assert_eq!(out, b"0\n");
    }

    #[test]
    fn max_count_with_invert_goes_by_the_lines_that_do_not_match() {
        let inverted = |output| with_context(output, true, 0, 0);
        let found = up_to(2, inverted(Output::Lines), FOUR_FISH);
        assert_eq!(found, (Found::Selected, b"1:a\n--\n3:c\n".to_vec()));
        let found = up_to(4, inverted(Output::Lines), FOUR_FISH);
        assert_eq!(found.1, b"1:a\n--\n3:c\n4:d\n--\n7:g\n");
        let found = up_to(2, inverted(Output::Count), FOUR_FISH);
        assert_eq!(found, (Found::Selected, b"2\n".to_vec()));
        let found = up_to(9, inverted(Output::Count), FOUR_FISH);
        assert_eq!(found, (Found::Selected, b"6\n".to_vec()));
    }

    #[test]
    fn lines_after_the_last_selected_line_are_printed_as_context_whatever_they_hold() {
        // Lines 5 and 6 hold `fish` and are not looked at for it.
        let found = up_to(1, lines(0, 5), FOUR_FISH);
        assert_eq!(
            found,
            (Found::Selected, b"2:fish 2\n3-c\n4-d\n5-fish 5\n6-fish 6\n7-g\n".to_vec())
        );
        let found = up_to(2, lines(0, 2), FOUR_FISH);
        assert_eq!(found.1, b"2:fish 2\n3-c\n4-d\n5:fish 5\n6-fish 6\n7-g\n");
        let found = up_to(1, lines(0, 1), FOUR_FISH);
        assert_eq!(found.1, b"2:fish 2\n3-c\n");
    }

    #[test]
    fn lines_after_the_last_selected_line_end_with_the_input() {
        let found = up_to(4, lines(0, 5), FOUR_FISH);
        assert_eq!(
            found.1,
            b"2:fish 2\n3-c\n4-d\n5:fish 5\n6:fish 6\n7-g\n8-h\n9:fish 9\n10-j\n"
        );
        assert_eq!(up_to(1, lines(0, 5), b"fish 1").1, b"1:fish 1\n");
    }

    #[test]
    fn input_is_read_as_far_as_the_context_after_the_last_selected_line_and_no_further() {
        let (result, out) = up_to_and_no_further(1, lines(0, 2), b"fish 1\nb\nc\nd\n");
        assert_eq!(result.unwrap(), Found::Selected);
        assert_eq!(out, b"1:fish 1\n2-b\n3-c\n");
        let (result, _) = up_to_and_no_further(1, lines(0, 3), b"fish 1\nb\nc\n");
        assert!(matches!(result, Err(Error::Read(_))));
    }

    #[test]
    fn input_that_has_ended_is_not_read_again_for_the_context_after_a_selected_line() {
        /// Input that gives `fish`, then ends, then fails.
        struct EndsOnce(u8);
        impl io::Read for EndsOnce {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                self.0 += 1;
                match self.0 {
                    1 => {
                        buf[..5].copy_from_slice(b"fish\n");
                        Ok(5)
                    }
                    2 => Ok(0),
                    _ => Err(io::Error::other("read after the end")),
                }
            }
        }

        // The limit is not reached, with lines still to print after the
        // selected line.
        let matcher = matching("fish");
        let mut printer = Printer::new(NoColor::new(Vec::new()), printer::Options {
            file_name: false,
            line_number: false,
            group_separator: true,
            only_matching: false,
        });
        let options = max_count(2, lines(0, 3));
        let input = io::BufReader::new(EndsOnce(0));
        let result = search(input, &matcher, &options, &mut printer);
        assert_eq!(result.unwrap(), Found::Selected);
    }

    #[test]
    fn max_count_leaves_the_lines_before_a_selected_line_as_they_are() {
        let found = up_to(2, lines(2, 0), FOUR_FISH);
        assert_eq!(found.1, b"1-a\n2:fish 2\n3-c\n4-d\n5:fish 5\n");
        let found = up_to(2, lines(1, 1), FOUR_FISH);
        assert_eq!(found.1, b"1-a\n2:fish 2\n3-c\n4-d\n5:fish 5\n6-fish 6\n");
    }

    #[test]
    fn max_count_with_invert_and_context_prints_the_lines_after_as_context_too() {
        let inverted = with_context(Output::Lines, true, 0, 3);
        let found = up_to(2, inverted, FOUR_FISH);
        assert_eq!(found.1, b"1:a\n2-fish 2\n3:c\n4-d\n5-fish 5\n6-fish 6\n");
    }

    #[test]
    fn max_count_with_only_matching_prints_every_part_of_the_last_selected_line() {
        let input = b"fish fish\nfish\nfish\n";
        let found = parts(max_count(1, lines(0, 0)), input);
        assert_eq!(found, (Found::Selected, b"1:fish\n1:fish\n".to_vec()));
        // The lines after it are context lines, of which nothing is printed.
        let found = parts(max_count(1, lines(0, 2)), input);
        assert_eq!(found.1, b"1:fish\n1:fish\n");
        // With invert a context line is taken to match, and its parts are
        // printed.
        let inverted = with_context(Output::Lines, true, 0, 2);
        let found = parts(max_count(1, inverted), b"a\nfish fish\nc\n");
        assert_eq!(found.1, b"2-fish\n2-fish\n");
    }

    #[test]
    fn lines_after_the_last_selected_line_end_before_a_line_with_a_nul() {
        // The first chunk is `fish 1\nb`, with no NUL in it.
        let input = b"fish 1\nb\nc\0\nd\n";
        for options in [lines(0, 3), skipping_binary(&lines(0, 3))] {
            let found = context_in_chunks(&max_count(1, options), 8, input);
            assert_eq!(found, (Found::Selected, b"1:fish 1\n2-b\n".to_vec()));
        }
    }

    #[test]
    fn max_count_changes_nothing_for_file_name_and_quiet() {
        let found = |output| up_to(3, with_context(output, false, 0, 2), FOUR_FISH);
        assert_eq!(found(Output::FileName), (Found::Selected, b"input.txt\n".to_vec()));
        assert_eq!(found(Output::Quiet), (Found::Selected, Vec::new()));
    }

    /// Searches for `pattern` with coloured output and line numbers. Gives
    /// what was printed, with `[` and `]` standing for the start and the
    /// end of a coloured part of a line and every other colour left out.
    fn colored(pattern: &str, options: &Options, input: &[u8]) -> String {
        let matcher = matching(pattern);
        let printer_options = printer::Options {
            file_name: false,
            line_number: true,
            group_separator: true,
            only_matching: false,
        };
        let mut out = termcolor::Ansi::new(Vec::new());
        let mut printer = Printer::new(&mut out, printer_options);
        printer.begin_file(Path::new("input.txt"));
        search(input, &matcher, options, &mut printer).unwrap();
        let out = String::from_utf8(out.into_inner()).unwrap();
        // A part is bold and red, and nothing else is bold.
        let out = out.replace("\x1b[1m\x1b[31m", "[");
        let out = out.replace("\x1b[32m", "").replace("\x1b[36m", "");
        let mut marked = String::new();
        let mut in_part = false;
        for piece in out.split_inclusive("\x1b[0m") {
            let (text, ended) = match piece.strip_suffix("\x1b[0m") {
                Some(text) => (text, true),
                None => (piece, false),
            };
            in_part |= text.contains('[');
            marked.push_str(text);
            if ended && in_part {
                marked.push(']');
                in_part = false;
            }
        }
        marked
    }

    #[test]
    fn parts_that_match_are_colored_in_a_selected_line() {
        let input = b"one fish, two fish\nbirds\nred fish\r\n";
        assert_eq!(
            colored("fish", &LINES, input),
            "1:one [fish], two [fish]\n--\n3:red [fish]\r\n"
        );
        assert_eq!(
            colored("^one|fish$|d", &LINES, input),
            "1:[one] fish, two [fish]\n2:bir[d]s\n3:re[d] fish\r\n"
        );
        // A part that reaches the `\r` before the `\n` takes it in.
        assert_eq!(colored("fish.$", &LINES, input), "3:red [fish\r]\n");
    }

    #[test]
    fn line_selected_by_an_empty_match_has_no_colored_part() {
        assert_eq!(colored("x*", &LINES, b"fish\nax\n"), "1:fish\n2:a[x]\n");
        assert_eq!(colored("", &LINES, b"fish\n"), "1:fish\n");
    }

    #[test]
    fn with_several_patterns_the_parts_of_all_of_them_are_colored() {
        let input = b"red fish, blue cat\n";
        assert_eq!(colored("cat\nfish\nred fish", &LINES, input), "1:[red fish], blue [cat]\n");
    }

    #[test]
    fn context_line_has_no_colored_part() {
        let input = b"a\none fish\nc\n";
        assert_eq!(colored("fish", &lines(1, 1), input), "1-a\n2:one [fish]\n3-c\n");
    }

    #[test]
    fn with_invert_the_parts_are_colored_in_the_context_lines() {
        let input = b"one fish\nbirds\nred fish\nfrog\nnewt\n";
        // A selected line is one without `fish`, so it has no part to
        // colour.
        assert_eq!(colored("fish", &INVERT, input), "2:birds\n--\n4:frog\n5:newt\n");
        let around = with_context(Output::Lines, true, 1, 1);
        assert_eq!(
            colored("fish", &around, input),
            "1-one [fish]\n2:birds\n3-red [fish]\n4:frog\n5:newt\n"
        );
    }

    #[test]
    fn line_after_the_last_one_that_max_count_allows_has_no_colored_part() {
        let input = b"one fish\nred fish\nfrog\n";
        assert_eq!(
            colored("fish", &max_count(1, lines(0, 2)), input),
            "1:one [fish]\n2-red fish\n3-frog\n"
        );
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
            group_separator: false,
            only_matching: false,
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

    /// Text of short lines out of a few characters, so that short patterns
    /// match some lines and not others. The same `seed` gives the same text.
    fn sample(seed: u64, lines: usize, characters: &[&[u8]]) -> Vec<u8> {
        let mut state = seed;
        let mut next = |below: usize| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (state >> 33) as usize % below
        };
        let mut text = Vec::new();
        for _ in 0..lines {
            for _ in 0..next(6) {
                text.extend_from_slice(characters[next(characters.len())]);
            }
            text.push(b'\n');
        }
        text
    }

    /// Searches input that is read in chunks of `chunk` bytes. Gives what
    /// the search came to and what was printed, with line numbers and the
    /// `--` between groups.
    fn searched(
        matcher: &Matcher,
        options: &Options,
        chunk: usize,
        input: &[u8],
    ) -> (Found, Vec<u8>) {
        let printer_options = printer::Options {
            file_name: false,
            line_number: true,
            group_separator: true,
            only_matching: false,
        };
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, printer_options);
        printer.begin_file(Path::new("input.txt"));
        let input = io::BufReader::with_capacity(chunk, input);
        let found = search(input, matcher, options, &mut printer).unwrap();
        (found, out.into_inner())
    }

    /// The same search, stopped after `max` selected lines.
    fn limit(max: u64, options: &Options) -> Options {
        Options {
            binary: options.binary,
            ..max_count(max, skipping_binary(options))
        }
    }

    #[test]
    fn passing_over_lines_in_blocks_changes_nothing_that_a_search_comes_to() {
        let patterns = [
            "ab",
            "b",
            "zzz",
            "",
            "^ab ",
            " ab$",
            r"a\s+b",
            "(?s)a.*b",
            "[^a]+b",
            r"\bab\b",
            "ab \n^ba ",
            "^a b\nb a$\nzzz",
            // With text that is frequent in these lines, so that some
            // blocks are searched and some are not.
            "^[ab]+ ab",
            "[ab]+ ba$",
            "^a b$",
            "^ab [ab]+",
            "^[ab]+ ab\nzzz",
        ];
        // Some of them again as whole words.
        let whole_words = ["ab", "b", "", "^ab ", "a b\nba", "^[ab]+ ab"];
        let plain = patterns.iter().map(|&pattern| (pattern, matching(pattern)));
        let whole = whole_words.iter().map(|&pattern| (pattern, matching_whole_words(pattern)));
        // And some as whole lines.
        let whole_lines = ["aba", "ab a", "a b\nbab", "[ab]+ ab"];
        let line = whole_lines.iter().map(|&pattern| (pattern, matching_whole_lines(pattern)));
        let matchers: Vec<(&str, Matcher)> = plain.chain(whole).chain(line).collect();
        let mut all = Vec::new();
        for (before, after) in [(0, 0), (2, 0), (0, 2), (1, 3)] {
            all.push(lines(before, after));
        }
        all.extend([COUNT, FILE_NAME, QUIET, INVERT, with_context(Output::Lines, true, 1, 1)]);
        // Each of them again with a limit on the selected lines, and each of
        // all those again for a file found under a folder.
        let limited: Vec<Options> = all.iter().map(|options| limit(2, options)).collect();
        all.extend(limited);
        let under_a_folder: Vec<Options> = all.iter().map(skipping_binary).collect();
        all.extend(under_a_folder);

        let text = sample(1, 150, &[b"a", b"b", b" "]);
        let mixed: &[&[u8]] = &[b"a", b"b", b" ", b"\r", "\u{e9}".as_bytes()];
        let mut without_last_newline = sample(2, 150, mixed);
        without_last_newline.extend_from_slice(b"ab");
        let mut turns_binary = sample(3, 150, &[b"a", b"b", b" "]);
        turns_binary[300] = 0;
        let inputs = [&text, &without_last_newline, &turns_binary];

        for (pattern, in_blocks) in matchers {
            assert!(in_blocks.searches_blocks(), "pattern {pattern:?}");
            let line_by_line = in_blocks.clone().line_by_line();
            for (number, options) in all.iter().enumerate() {
                for input in inputs {
                    for chunk in [3, 64, 4096] {
                        assert_eq!(
                            searched(&in_blocks, options, chunk, input),
                            searched(&line_by_line, options, chunk, input),
                            "pattern {pattern:?}, options {number}, chunk {chunk}"
                        );
                    }
                }
            }
        }
    }

    /// A thousand lines, with `fish` on lines 400 and 900.
    fn thousand() -> Vec<u8> {
        let mut input = Vec::new();
        for number in 1..=1000 {
            match number {
                400 | 900 => input.extend_from_slice(b"fish\n"),
                _ => input.extend_from_slice(format!("line {number}\n").as_bytes()),
            }
        }
        input
    }

    #[test]
    fn lines_that_are_passed_over_are_counted_in_the_line_numbers() {
        let matcher = matching("fish");
        for chunk in [16, 100, 8192, 100_000] {
            let (found, out) = searched(&matcher, &LINES, chunk, &thousand());
            assert_eq!(found, Found::Selected);
            assert_eq!(out, b"400:fish\n--\n900:fish\n", "chunk {chunk}");
            let (_, out) = searched(&matcher, &COUNT, chunk, &thousand());
            assert_eq!(out, b"2\n", "chunk {chunk}");
        }
    }

    #[test]
    fn lines_before_a_selected_line_are_printed_after_others_were_passed_over() {
        let matcher = matching("fish");
        for chunk in [16, 100, 8192, 100_000] {
            let (_, out) = searched(&matcher, &lines(2, 1), chunk, &thousand());
            let expected = "398-line 398\n399-line 399\n400:fish\n401-line 401\n--\n\
                            898-line 898\n899-line 899\n900:fish\n901-line 901\n";
            assert_eq!(String::from_utf8(out).unwrap(), expected, "chunk {chunk}");
        }
    }

    #[test]
    fn nul_in_a_line_that_is_passed_over_makes_the_input_binary_from_there() {
        let matcher = matching("fish");
        // The first chunk has no NUL in it.
        let mut input = thousand();
        let line_500 = input.windows(8).position(|bytes| bytes == b"line 500").unwrap();
        input[line_500] = 0;
        let (found, out) = searched(&matcher, &LINES, 100, &input);
        assert_eq!(found, Found::InBinary);
        assert_eq!(out, b"400:fish\n");
        // Passed over, the search ends at that line.
        let (found, out) = searched(&matcher, &skipping_binary(&LINES), 100, &input);
        assert_eq!(found, Found::Selected);
        assert_eq!(out, b"400:fish\n");
        // A count is of the lines of a binary input as of any other.
        let (found, out) = searched(&matcher, &COUNT, 100, &input);
        assert_eq!(found, Found::Selected);
        assert_eq!(out, b"2\n");
    }

    #[test]
    fn input_that_has_ended_is_not_read_again_after_its_lines_were_passed_over() {
        /// Input that gives two lines, then ends, then fails.
        struct EndsOnce(u8);
        impl io::Read for EndsOnce {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                self.0 += 1;
                match self.0 {
                    1 => {
                        buf[..4].copy_from_slice(b"a\nb\n");
                        Ok(4)
                    }
                    2 => Ok(0),
                    _ => Err(io::Error::other("read after the end")),
                }
            }
        }

        let matcher = matching("fish");
        for options in [&LINES, &COUNT, &FILE_NAME, &QUIET, &lines(2, 2)] {
            let mut printer = Printer::new(NoColor::new(Vec::new()), printer::Options {
                file_name: false,
                line_number: false,
                group_separator: true,
                only_matching: false,
            });
            let input = io::BufReader::new(EndsOnce(0));
            let result = search(input, &matcher, options, &mut printer);
            assert_eq!(result.unwrap(), Found::Nothing);
        }
    }

    #[test]
    fn read_that_was_interrupted_is_tried_again() {
        /// Input that is interrupted before each of its two lines.
        struct Interrupted(u8);
        impl io::Read for Interrupted {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                self.0 += 1;
                match self.0 {
                    1 | 3 => Err(io::ErrorKind::Interrupted.into()),
                    2 | 4 => {
                        buf[..5].copy_from_slice(b"fish\n");
                        Ok(5)
                    }
                    _ => Ok(0),
                }
            }
        }

        for pattern in ["fish", "x"] {
            let mut out = NoColor::new(Vec::new());
            let mut printer = Printer::new(&mut out, printer::Options {
                file_name: false,
                line_number: false,
                group_separator: false,
                only_matching: false,
            });
            let input = io::BufReader::new(Interrupted(0));
            let result = search(input, &matching(pattern), &COUNT, &mut printer);
            assert!(result.is_ok(), "pattern {pattern:?}");
            let count: &[u8] = if pattern == "fish" { b"2\n" } else { b"0\n" };
            assert_eq!(out.into_inner(), count);
        }
    }

    #[test]
    fn wait_for_the_next_block_doubles_while_blocks_pass_over_too_little() {
        let mut pace = Pace::new();
        // A line that may match and nothing passed over: that line is read,
        // and each time more lines after it.
        let waits: Vec<usize> = (0..6)
            .map(|_| {
                pace.set(true, 0, 0);
                pace.wait
            })
            .collect();
        assert_eq!(waits, [1, 2, 4, 8, 16, 32]);
        // Too few lines passed over count the same.
        pace.set(true, Pace::WORTH - 1, 0);
        assert_eq!(pace.wait, 64);
        // After a block that is worth it, the next comes right after the
        // line that may match, or at once if there is no such line.
        pace.set(true, Pace::WORTH, 0);
        assert_eq!(pace.wait, 1);
        pace.set(false, 1000, 0);
        assert_eq!(pace.wait, 0);
        // Each such block halves what the next one costs that is not.
        pace.set(true, 0, 0);
        assert_eq!(pace.wait, 32);
        for _ in 0..6 {
            pace.set(false, 1000, 0);
        }
        pace.set(true, 0, 0);
        assert_eq!(pace.wait, 1);
    }

    #[test]
    fn wait_doubles_while_blocks_are_not_searched() {
        let mut pace = Pace::new();
        let waits: Vec<usize> = (0..5)
            .map(|_| {
                pace.rest();
                pace.wait
            })
            .collect();
        assert_eq!(waits, [16, 32, 64, 128, 256]);
        // It starts again after a block that is searched, whatever comes
        // of that block.
        pace.set(true, Pace::WORTH, 0);
        assert_eq!(pace.wait, 1);
        pace.rest();
        assert_eq!(pace.wait, 16);
        pace.rest();
        assert_eq!(pace.wait, 32);
        pace.set(false, 0, 0);
        pace.rest();
        assert_eq!(pace.wait, 16);
        // A block that is not searched leaves the wait alone that follows
        // a block that passes over too little.
        let mut pace = Pace::new();
        for _ in 0..10 {
            pace.rest();
        }
        pace.set(true, 0, 0);
        assert_eq!(pace.wait, 1);
    }

    #[test]
    fn lines_kept_for_the_context_are_read_before_the_next_block() {
        let mut pace = Pace::new();
        pace.set(true, 100, 3);
        assert_eq!(pace.wait, 4);
        pace.set(false, 100, 3);
        assert_eq!(pace.wait, 3);
    }

    #[test]
    fn block_that_passes_over_nothing_is_followed_by_a_line() {
        // As when the buffer holds no whole line.
        let mut pace = Pace::new();
        pace.set(false, 0, 0);
        assert_eq!(pace.wait, 1);
    }

    #[test]
    fn whole_lines_end_at_the_last_newline() {
        assert_eq!(whole_lines(b"a\nb\nc"), b"a\nb\n");
        assert_eq!(whole_lines(b"a\nb\n"), b"a\nb\n");
        assert_eq!(whole_lines(b"\n"), b"\n");
        assert_eq!(whole_lines(b"abc"), b"");
        assert_eq!(whole_lines(b""), b"");
    }

    #[test]
    fn last_lines_are_found_from_the_end() {
        // (lines, how many are asked for, where they start, how many)
        let cases: &[(&[u8], usize, usize, usize)] = &[
            (b"a\nbb\nccc\n", 0, 9, 0),
            (b"a\nbb\nccc\n", 1, 5, 1),
            (b"a\nbb\nccc\n", 2, 2, 2),
            (b"a\nbb\nccc\n", 3, 0, 3),
            (b"a\nbb\nccc\n", 4, 0, 3),
            (b"a\nbb\nccc\n", usize::MAX, 0, 3),
            (b"\n\n\n", 2, 1, 2),
            (b"a\n", 1, 0, 1),
            (b"", 2, 0, 0),
        ];
        for &(lines, count, start, found) in cases {
            assert_eq!(last_lines(lines, count), (start, found), "{lines:?}, {count}");
        }
    }

    #[test]
    fn newlines_are_counted_and_a_nul_is_seen_in_text_of_any_length() {
        for length in [0, 1, 127, 128, 129, 255, 256, 257, 1000, 10_000] {
            let mut text = vec![b'a'; length];
            assert_eq!(count_newlines(&text), 0, "length {length}");
            assert!(!has_nul(&text), "length {length}");
            for at in [0, length / 2, length.saturating_sub(1)] {
                if at < length {
                    text[at] = b'\n';
                    assert_eq!(count_newlines(&text), 1, "length {length}, at {at}");
                    text[at] = 0;
                    assert!(has_nul(&text), "length {length}, at {at}");
                    text[at] = b'a';
                }
            }
            let newlines = vec![b'\n'; length];
            assert_eq!(count_newlines(&newlines), length as u64, "length {length}");
        }
    }
}
