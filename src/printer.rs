//! Output formatting and colour.

use std::io::{self, IsTerminal};
use std::ops::Range;
use std::path::Path;

use termcolor::{Ansi, BufferedStandardStream, Color, ColorChoice, ColorSpec, NoColor, WriteColor};

#[derive(Clone, Copy)]
pub struct Options {
    /// Print the name of the file before each line.
    pub file_name: bool,
    pub line_number: bool,
    /// Write a line of `--` between two printed lines that are not next to
    /// each other in one file, as grep does when context lines are asked for.
    pub group_separator: bool,
    /// Print only the parts of a line that match, each on a line of its own,
    /// in place of the line.
    pub only_matching: bool,
}

/// When the output is coloured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Coloring {
    /// When standard output is a terminal that takes colours.
    Auto,
    Always,
    Never,
}

/// The line that stands between two groups of lines, without its `\n`.
const GROUP_SEPARATOR: &[u8] = b"--";

/// What each piece of the output is coloured with. The colours are grep's.
struct Colors {
    file_name: ColorSpec,
    line_number: ColorSpec,
    /// The `:` or `-` after a file name or a line number, and the `--`
    /// between groups.
    separator: ColorSpec,
    /// A part of a line that matches.
    matched: ColorSpec,
}

impl Colors {
    fn new() -> Colors {
        let plain = |color| {
            let mut spec = ColorSpec::new();
            // Each coloured piece is followed by a reset, so none is needed
            // before the next.
            spec.set_fg(Some(color)).set_reset(false);
            spec
        };
        let mut matched = plain(Color::Red);
        matched.set_bold(true);
        Colors {
            file_name: plain(Color::Magenta),
            line_number: plain(Color::Green),
            separator: plain(Color::Cyan),
            matched,
        }
    }
}

pub struct Printer<W> {
    out: W,
    options: Options,
    colors: Colors,
    /// The name of the file being searched, as the bytes it was given in.
    file_name: Vec<u8>,
    /// The number of the line written last, if a line of the file being
    /// searched has been written. A line that was handed over counts, also
    /// when nothing was written of it.
    last_line: Option<u64>,
    /// Whether a line of any file has been written, counted the same way.
    any_line: bool,
}

impl Printer<BufferedStandardStream> {
    /// The printer that writes to standard output, through a buffer.
    pub fn stdout(options: Options, coloring: Coloring) -> Self {
        let choice = match coloring {
            Coloring::Always => ColorChoice::Always,
            Coloring::Never => ColorChoice::Never,
            // `ColorChoice::Auto` goes by `TERM` and `NO_COLOR`, and leaves
            // out whether the output is a terminal at all.
            Coloring::Auto if io::stdout().is_terminal() => ColorChoice::Auto,
            Coloring::Auto => ColorChoice::Never,
        };
        Printer::new(BufferedStandardStream::stdout(choice), options)
    }
}

/// Makes printers that write into memory what the printer it came from
/// would write itself. With one, the output of a file can be put together
/// on another thread and written when its turn comes.
#[derive(Clone, Copy)]
pub struct Holder {
    options: Options,
    colored: bool,
    limit: usize,
}

impl Holder {
    /// A printer for the lines of the file at `path`.
    pub fn printer(&self, path: &Path) -> Printer<Memory> {
        let bytes = Limited {
            bytes: Vec::new(),
            limit: self.limit,
        };
        let out = match self.colored {
            true => Memory(Escapes::Colored(Ansi::new(bytes))),
            false => Memory(Escapes::Plain(NoColor::new(bytes))),
        };
        let mut printer = Printer::new(out, self.options);
        printer.begin_file(path);
        printer
    }
}

impl Printer<Memory> {
    /// What was written, to be handed to `write_held`.
    pub fn into_held(self) -> Held {
        let bytes = match self.out.0 {
            Escapes::Plain(out) => out.into_inner().bytes,
            Escapes::Colored(out) => out.into_inner().bytes,
        };
        Held {
            bytes,
            any_line: self.any_line,
        }
    }
}

/// The output of one file, held in memory.
pub struct Held {
    bytes: Vec<u8>,
    /// Whether a line of the file was written, as for `Printer::any_line`.
    any_line: bool,
}

/// Where a printer made by a `Holder` writes: into memory, with the escapes
/// for the colours if the output has them. A write that would hold more
/// than the limit fails.
pub struct Memory(Escapes);

enum Escapes {
    Plain(NoColor<Limited>),
    Colored(Ansi<Limited>),
}

struct Limited {
    bytes: Vec<u8>,
    limit: usize,
}

impl io::Write for Limited {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.bytes.len() + bytes.len() > self.limit {
            return Err(io::Error::new(io::ErrorKind::Other, "too much to hold in memory"));
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl io::Write for Memory {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        match &mut self.0 {
            Escapes::Plain(out) => out.write(bytes),
            Escapes::Colored(out) => out.write(bytes),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl WriteColor for Memory {
    fn supports_color(&self) -> bool {
        matches!(self.0, Escapes::Colored(_))
    }

    fn set_color(&mut self, spec: &ColorSpec) -> io::Result<()> {
        match &mut self.0 {
            Escapes::Plain(out) => out.set_color(spec),
            Escapes::Colored(out) => out.set_color(spec),
        }
    }

    fn reset(&mut self) -> io::Result<()> {
        match &mut self.0 {
            Escapes::Plain(out) => out.reset(),
            Escapes::Colored(out) => out.reset(),
        }
    }
}

impl<W: WriteColor> Printer<W> {
    pub fn new(out: W, options: Options) -> Self {
        Printer {
            out,
            options,
            colors: Colors::new(),
            file_name: Vec::new(),
            last_line: None,
            any_line: false,
        }
    }

    /// Names the file that the lines printed from here on come from.
    pub fn begin_file(&mut self, path: &Path) {
        self.file_name.clear();
        self.file_name
            .extend_from_slice(path.as_os_str().as_encoded_bytes());
        self.last_line = None;
    }

    /// What it takes to print the lines of a file into memory, no more than
    /// `limit` bytes of them, and write them here later with `write_held`.
    /// `None` when that cannot be done: on a Windows console the colours
    /// are not bytes in the output but calls made while it is written.
    pub fn holder(&self, limit: usize) -> Option<Holder> {
        (!self.out.is_synchronous()).then(|| Holder {
            options: self.options,
            colored: self.out.supports_color(),
            limit,
        })
    }

    /// Writes the output of a file that was held in memory. It comes out as
    /// if the file had been printed here, after the files before it.
    pub fn write_held(&mut self, held: &Held) -> io::Result<()> {
        // The first line of a file starts a group. Its printer could not
        // know of the files before it.
        if held.any_line {
            if self.options.group_separator && self.any_line {
                self.group_separator()?;
            }
            self.any_line = true;
        }
        self.out.write_all(&held.bytes)
    }

    /// Whether the places of the parts of a line that match are of use: to
    /// print only those, or to colour them. Finding them costs a search of
    /// the line, so they are not asked for otherwise.
    pub fn wants_parts(&self) -> bool {
        self.options.only_matching || self.out.supports_color()
    }

    /// Writes one selected line. `line` holds the bytes read from the input,
    /// with the line ending if there was one; a line without one gets `\n`.
    /// The lines of a file are written in the order they have in it.
    ///
    /// `parts` names the parts of the line that match, from left to right,
    /// and can be left empty unless `wants_parts` says otherwise. They are
    /// coloured. With `only_matching` they are all that is written, each on
    /// a line of its own with the prefix of the line. A line with no parts
    /// then counts as a line all the same: the `--` between groups goes
    /// where it would if the lines were written whole.
    pub fn selected(&mut self, number: u64, line: &[u8], parts: &[Range<usize>]) -> io::Result<()> {
        self.line(number, line, parts, b":")
    }

    /// Writes one line that is not selected but printed with a selected line
    /// near it. It differs from a selected line in what comes after the file
    /// name and the line number: `-`, where a selected line has `:`.
    pub fn context(&mut self, number: u64, line: &[u8], parts: &[Range<usize>]) -> io::Result<()> {
        self.line(number, line, parts, b"-")
    }

    fn line(
        &mut self,
        number: u64,
        line: &[u8],
        parts: &[Range<usize>],
        after_prefix: &[u8],
    ) -> io::Result<()> {
        self.begin_line(number)?;
        if self.options.only_matching {
            for part in parts {
                self.line_prefix(number, after_prefix)?;
                self.matched(&line[part.clone()])?;
                self.out.write_all(b"\n")?;
            }
            return Ok(());
        }
        self.line_prefix(number, after_prefix)?;
        let mut written = 0;
        for part in parts {
            self.out.write_all(&line[written..part.start])?;
            self.matched(&line[part.clone()])?;
            written = part.end;
        }
        self.out.write_all(&line[written..])?;
        if !line.ends_with(b"\n") {
            self.out.write_all(b"\n")?;
        }
        Ok(())
    }

    /// Takes note of the line that is written next, and writes the `--`
    /// that comes before it if it starts a group.
    fn begin_line(&mut self, number: u64) -> io::Result<()> {
        // A group ends where a line of the file was left out, and at the end
        // of the file.
        let follows_last = self.last_line.is_some_and(|last| last + 1 == number);
        if self.options.group_separator && self.any_line && !follows_last {
            self.group_separator()?;
        }
        self.last_line = Some(number);
        self.any_line = true;
        Ok(())
    }

    fn group_separator(&mut self) -> io::Result<()> {
        self.out.set_color(&self.colors.separator)?;
        self.out.write_all(GROUP_SEPARATOR)?;
        self.out.reset()?;
        self.out.write_all(b"\n")
    }

    fn line_prefix(&mut self, number: u64, after_prefix: &[u8]) -> io::Result<()> {
        self.file_name_prefix(after_prefix)?;
        if self.options.line_number {
            self.out.set_color(&self.colors.line_number)?;
            write!(self.out, "{number}")?;
            self.out.reset()?;
            self.separator(after_prefix)?;
        }
        Ok(())
    }

    /// Writes a part of a line that matches.
    fn matched(&mut self, part: &[u8]) -> io::Result<()> {
        self.out.set_color(&self.colors.matched)?;
        self.out.write_all(part)?;
        self.out.reset()
    }

    /// Writes the `:` or `-` that ends a part of the prefix.
    fn separator(&mut self, separator: &[u8]) -> io::Result<()> {
        self.out.set_color(&self.colors.separator)?;
        self.out.write_all(separator)?;
        self.out.reset()
    }

    /// Writes how many lines of the current file were selected.
    pub fn count(&mut self, selected: u64) -> io::Result<()> {
        self.file_name_prefix(b":")?;
        writeln!(self.out, "{selected}")
    }

    /// Writes the name of the current file on a line of its own, whether or
    /// not lines get the file name as a prefix.
    pub fn file_name_only(&mut self) -> io::Result<()> {
        self.file_name()?;
        self.out.write_all(b"\n")
    }

    fn file_name_prefix(&mut self, after_prefix: &[u8]) -> io::Result<()> {
        if self.options.file_name {
            self.file_name()?;
            self.separator(after_prefix)?;
        }
        Ok(())
    }

    fn file_name(&mut self) -> io::Result<()> {
        self.out.set_color(&self.colors.file_name)?;
        self.out.write_all(&self.file_name)?;
        self.out.reset()
    }

    /// Sends everything written so far on to the output.
    pub fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use termcolor::{Ansi, NoColor};

    fn print(line_number: bool, lines: &[(u64, &[u8])]) -> Vec<u8> {
        let options = Options {
            file_name: false,
            line_number,
            group_separator: false,
            only_matching: false,
        };
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, options);
        for &(number, line) in lines {
            printer.selected(number, line, &[]).unwrap();
        }
        out.into_inner()
    }

    /// Prints one line from each file, as line 5.
    fn print_files(line_number: bool, files: &[(&Path, &[u8])]) -> Vec<u8> {
        let options = Options {
            file_name: true,
            line_number,
            group_separator: false,
            only_matching: false,
        };
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, options);
        for &(path, line) in files {
            printer.begin_file(path);
            printer.selected(5, line, &[]).unwrap();
        }
        out.into_inner()
    }

    #[test]
    fn line_only_by_default() {
        assert_eq!(print(false, &[(3, b"foo\n"), (12, b"bar\n")]), b"foo\nbar\n");
    }

    #[test]
    fn line_number_prefix() {
        assert_eq!(
            print(true, &[(3, b"foo\n"), (12, b"bar\n")]),
            b"3:foo\n12:bar\n"
        );
    }

    #[test]
    fn line_without_ending_gets_a_newline() {
        assert_eq!(print(false, &[(1, b"foo")]), b"foo\n");
        assert_eq!(print(true, &[(1, b"")]), b"1:\n");
    }

    #[test]
    fn bytes_and_crlf_are_written_unchanged() {
        assert_eq!(print(true, &[(7, b"a\xffb\r\n")]), b"7:a\xffb\r\n");
    }

    #[test]
    fn file_name_prefix_follows_the_file_being_searched() {
        let files: &[(&Path, &[u8])] = &[
            (Path::new("b.txt"), b"foo\n"),
            (Path::new("sub/a.txt"), b"bar"),
        ];
        assert_eq!(print_files(false, files), b"b.txt:foo\nsub/a.txt:bar\n");
    }

    #[test]
    fn file_name_comes_before_the_line_number() {
        let files: &[(&Path, &[u8])] = &[(Path::new("a.txt"), b"foo\n")];
        assert_eq!(print_files(true, files), b"a.txt:5:foo\n");
    }

    #[test]
    fn file_name_is_not_printed_unless_asked_for() {
        let options = Options {
            file_name: false,
            line_number: false,
            group_separator: false,
            only_matching: false,
        };
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, options);
        printer.begin_file(Path::new("a.txt"));
        printer.selected(1, b"foo\n", &[]).unwrap();
        assert_eq!(out.into_inner(), b"foo\n");
    }

    /// What a line is written as: selected, or as context.
    #[derive(Clone, Copy)]
    enum Kind {
        Selected,
        Context,
    }
    use Kind::{Context, Selected};

    /// Prints the lines of each file in turn, with `--` between groups.
    fn print_groups(options: Options, files: &[(&str, &[(Kind, u64)])]) -> Vec<u8> {
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, options);
        for &(path, lines) in files {
            printer.begin_file(Path::new(path));
            for &(kind, number) in lines {
                match kind {
                    Selected => printer.selected(number, b"foo\n", &[]).unwrap(),
                    Context => printer.context(number, b"bar\n", &[]).unwrap(),
                }
            }
        }
        out.into_inner()
    }

    const fn grouped(file_name: bool, line_number: bool) -> Options {
        Options {
            file_name,
            line_number,
            group_separator: true,
            only_matching: false,
        }
    }

    /// The same, printing only the parts of a line.
    const fn parts_only(file_name: bool, line_number: bool) -> Options {
        Options {
            only_matching: true,
            ..grouped(file_name, line_number)
        }
    }

    #[test]
    fn context_line_has_a_dash_where_a_selected_line_has_a_colon() {
        let files: &[(&str, &[(Kind, u64)])] = &[("a.txt", &[(Context, 4), (Selected, 5)])];
        assert_eq!(print_groups(grouped(false, false), files), b"bar\nfoo\n");
        assert_eq!(print_groups(grouped(false, true), files), b"4-bar\n5:foo\n");
        assert_eq!(
            print_groups(grouped(true, false), files),
            b"a.txt-bar\na.txt:foo\n"
        );
        assert_eq!(
            print_groups(grouped(true, true), files),
            b"a.txt-4-bar\na.txt:5:foo\n"
        );
    }

    #[test]
    fn context_line_is_written_like_a_selected_line_otherwise() {
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, grouped(false, true));
        printer.context(1, b"a\xffb\r\n", &[]).unwrap();
        printer.context(2, b"no ending", &[]).unwrap();
        printer.context(3, b"", &[]).unwrap();
        assert_eq!(out.into_inner(), b"1-a\xffb\r\n2-no ending\n3-\n");
    }

    #[test]
    fn group_separator_comes_between_lines_that_are_not_next_to_each_other() {
        let files: &[(&str, &[(Kind, u64)])] = &[(
            "a.txt",
            &[
                (Context, 2),
                (Selected, 3),
                (Selected, 4),
                (Context, 5),
                (Context, 7),
                (Selected, 8),
                (Selected, 10),
                (Selected, 12),
                (Context, 13),
            ],
        )];
        assert_eq!(
            print_groups(grouped(false, true), files),
            b"2-bar\n3:foo\n4:foo\n5-bar\n--\n7-bar\n8:foo\n--\n10:foo\n--\n12:foo\n13-bar\n"
        );
    }

    #[test]
    fn group_separator_comes_between_the_lines_of_two_files() {
        let files: &[(&str, &[(Kind, u64)])] = &[
            ("a.txt", &[(Selected, 1), (Context, 2)]),
            ("none.txt", &[]),
            // Its first line is not line 1, and follows on the number of the
            // line before it, which was in another file.
            ("b.txt", &[(Context, 3), (Selected, 4)]),
            ("a.txt", &[(Selected, 5)]),
        ];
        assert_eq!(
            print_groups(grouped(true, false), files),
            b"a.txt:foo\na.txt-bar\n--\nb.txt-bar\nb.txt:foo\n--\na.txt:foo\n"
        );
    }

    #[test]
    fn group_separator_is_not_the_first_or_the_last_line() {
        let files: &[(&str, &[(Kind, u64)])] = &[
            ("none.txt", &[]),
            ("a.txt", &[(Context, 7), (Selected, 8)]),
            ("none.txt", &[]),
        ];
        assert_eq!(print_groups(grouped(false, true), files), b"7-bar\n8:foo\n");
    }

    #[test]
    fn group_separator_is_not_written_unless_asked_for() {
        let options = Options {
            file_name: true,
            line_number: true,
            group_separator: false,
            only_matching: false,
        };
        let files: &[(&str, &[(Kind, u64)])] = &[
            ("a.txt", &[(Selected, 1), (Selected, 5)]),
            ("b.txt", &[(Selected, 2)]),
        ];
        assert_eq!(
            print_groups(options, files),
            b"a.txt:1:foo\na.txt:5:foo\nb.txt:2:foo\n"
        );
    }

    #[test]
    fn group_separator_does_not_come_between_counts_or_file_names() {
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, grouped(true, true));
        printer.begin_file(Path::new("a.txt"));
        printer.count(3).unwrap();
        printer.file_name_only().unwrap();
        printer.begin_file(Path::new("b.txt"));
        printer.count(0).unwrap();
        printer.file_name_only().unwrap();
        assert_eq!(out.into_inner(), b"a.txt:3\na.txt\nb.txt:0\nb.txt\n");
    }

    #[test]
    fn parts_are_each_written_on_a_line_of_their_own_with_the_prefix_of_the_line() {
        let line = b"one fish, two fish";
        let parts = [4..8, 14..18];
        let print = |file_name, line_number| {
            let mut out = NoColor::new(Vec::new());
            let mut printer = Printer::new(&mut out, parts_only(file_name, line_number));
            printer.begin_file(Path::new("a.txt"));
            printer.selected(7, line, &parts).unwrap();
            printer.context(8, line, &parts[1..]).unwrap();
            out.into_inner()
        };
        assert_eq!(print(false, false), b"fish\nfish\nfish\n");
        assert_eq!(print(false, true), b"7:fish\n7:fish\n8-fish\n");
        assert_eq!(print(true, false), b"a.txt:fish\na.txt:fish\na.txt-fish\n");
        assert_eq!(print(true, true), b"a.txt:7:fish\na.txt:7:fish\na.txt-8-fish\n");
    }

    #[test]
    fn parts_are_written_with_the_bytes_they_have() {
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, parts_only(false, false));
        // The line ending is left out, whatever it is.
        printer.selected(1, b"a\xffb \r c\r\n", &[0..3, 4..5, 6..7]).unwrap();
        printer.selected(2, b"last", &[0..4]).unwrap();
        assert_eq!(out.into_inner(), b"a\xffb\n\r\nc\nlast\n");
    }

    #[test]
    fn line_with_no_parts_writes_nothing_and_counts_as_a_line_for_the_separator() {
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, parts_only(false, true));
        printer.begin_file(Path::new("a.txt"));
        // Lines 1 to 3 are one group, though only the first is seen.
        printer.selected(1, b"foo", &[0..3]).unwrap();
        printer.context(2, b"bar", &[]).unwrap();
        printer.selected(3, b"foo", &[0..3]).unwrap();
        // Line 5 starts a group and line 7 the next, though line 5 is not
        // seen.
        printer.selected(5, b"bar", &[]).unwrap();
        printer.selected(7, b"foo", &[0..3]).unwrap();
        assert_eq!(out.into_inner(), b"1:foo\n3:foo\n--\n--\n7:foo\n");

        // A line that is not seen is a first line too.
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, parts_only(false, true));
        printer.begin_file(Path::new("a.txt"));
        printer.selected(1, b"bar", &[]).unwrap();
        printer.begin_file(Path::new("b.txt"));
        printer.selected(1, b"foo", &[0..3]).unwrap();
        assert_eq!(out.into_inner(), b"--\n1:foo\n");
    }

    // The escapes that `termcolor::Ansi` writes for each piece, and the one
    // that ends every piece.
    const FILE: &str = "\x1b[35m";
    const NUMBER: &str = "\x1b[32m";
    const SEPARATOR: &str = "\x1b[36m";
    const MATCH: &str = "\x1b[1m\x1b[31m";
    const END: &str = "\x1b[0m";

    /// Prints with colours, and gives what was written as text.
    fn in_color(options: Options, print: impl FnOnce(&mut Printer<&mut Ansi<Vec<u8>>>)) -> String {
        let mut out = Ansi::new(Vec::new());
        let mut printer = Printer::new(&mut out, options);
        printer.begin_file(Path::new("a.txt"));
        print(&mut printer);
        String::from_utf8(out.into_inner()).unwrap()
    }

    #[test]
    fn parts_are_wanted_to_print_only_them_or_to_color_them() {
        let wants = |options| Printer::new(NoColor::new(Vec::new()), options).wants_parts();
        assert!(!wants(grouped(true, true)));
        assert!(wants(parts_only(false, false)));
        let wants = |options| Printer::new(Ansi::new(Vec::new()), options).wants_parts();
        assert!(wants(grouped(false, false)));
        assert!(wants(parts_only(false, false)));
    }

    #[test]
    fn parts_of_a_line_are_colored_and_the_rest_of_it_is_not() {
        let line = b"one fish, two fish\n";
        let out = in_color(grouped(false, false), |printer| {
            printer.selected(1, line, &[4..8, 14..18]).unwrap();
        });
        assert_eq!(out, format!("one {MATCH}fish{END}, two {MATCH}fish{END}\n"));
        // At the start of the line, next to each other, and up to its end.
        let out = in_color(grouped(false, false), |printer| {
            printer.selected(1, b"fishfish", &[0..4, 4..8]).unwrap();
            printer.selected(2, b"fish\r\n", &[0..4]).unwrap();
        });
        assert_eq!(out, format!("{MATCH}fish{END}{MATCH}fish{END}\n{MATCH}fish{END}\r\n"));
    }

    #[test]
    fn line_with_no_parts_has_no_color_in_its_text() {
        let out = in_color(grouped(false, false), |printer| {
            printer.selected(1, b"one fish\n", &[]).unwrap();
            printer.context(2, b"two birds", &[]).unwrap();
        });
        assert_eq!(out, "one fish\ntwo birds\n");
    }

    #[test]
    fn file_name_line_number_and_what_comes_after_each_are_colored() {
        fn print(printer: &mut Printer<&mut Ansi<Vec<u8>>>) {
            printer.selected(7, b"a fish\n", &[2..6]).unwrap();
            printer.context(8, b"bird\n", &[]).unwrap();
        }
        let colon = format!("{SEPARATOR}:{END}");
        let dash = format!("{SEPARATOR}-{END}");
        let file = format!("{FILE}a.txt{END}");
        let fish = format!("a {MATCH}fish{END}\n");
        assert_eq!(
            in_color(grouped(false, true), print),
            format!("{NUMBER}7{END}{colon}{fish}{NUMBER}8{END}{dash}bird\n")
        );
        assert_eq!(
            in_color(grouped(true, false), print),
            format!("{file}{colon}{fish}{file}{dash}bird\n")
        );
        assert_eq!(
            in_color(grouped(true, true), print),
            format!(
                "{file}{colon}{NUMBER}7{END}{colon}{fish}{file}{dash}{NUMBER}8{END}{dash}bird\n"
            )
        );
    }

    #[test]
    fn parts_of_a_context_line_are_colored_like_those_of_a_selected_line() {
        let out = in_color(grouped(false, true), |printer| {
            printer.context(3, b"a fish\n", &[2..6]).unwrap();
        });
        assert_eq!(out, format!("{NUMBER}3{END}{SEPARATOR}-{END}a {MATCH}fish{END}\n"));
    }

    #[test]
    fn group_separator_is_colored_and_its_line_ending_is_not() {
        let out = in_color(grouped(false, false), |printer| {
            printer.selected(1, b"foo\n", &[]).unwrap();
            printer.selected(5, b"bar\n", &[]).unwrap();
        });
        assert_eq!(out, format!("foo\n{SEPARATOR}--{END}\nbar\n"));
    }

    #[test]
    fn parts_printed_on_their_own_are_colored_each_with_the_colored_prefix() {
        let out = in_color(parts_only(true, true), |printer| {
            printer.selected(7, b"one fish, two fish\n", &[4..8, 14..18]).unwrap();
            printer.context(9, b"red fish\n", &[4..8]).unwrap();
        });
        let prefix = |separator| {
            format!("{FILE}a.txt{END}{SEPARATOR}{separator}{END}{NUMBER}")
        };
        let selected = format!("{}7{END}{SEPARATOR}:{END}{MATCH}fish{END}\n", prefix(':'));
        let context = format!("{}9{END}{SEPARATOR}-{END}{MATCH}fish{END}\n", prefix('-'));
        assert_eq!(out, format!("{selected}{selected}{SEPARATOR}--{END}\n{context}"));
    }

    #[test]
    fn count_has_a_colored_file_name_and_file_name_only_is_colored() {
        let out = in_color(grouped(true, true), |printer| {
            printer.count(3).unwrap();
            printer.file_name_only().unwrap();
        });
        assert_eq!(
            out,
            format!("{FILE}a.txt{END}{SEPARATOR}:{END}3\n{FILE}a.txt{END}\n")
        );
        // A count with no file name has nothing to colour.
        let out = in_color(grouped(false, true), |printer| printer.count(3).unwrap());
        assert_eq!(out, "3\n");
    }

    #[test]
    fn nothing_is_colored_when_the_output_takes_no_colors() {
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, grouped(true, true));
        printer.begin_file(Path::new("a.txt"));
        printer.selected(1, b"a fish\n", &[2..6]).unwrap();
        printer.context(2, b"a fish\n", &[2..6]).unwrap();
        printer.selected(7, b"fish\n", &[0..4]).unwrap();
        printer.count(3).unwrap();
        printer.file_name_only().unwrap();
        assert_eq!(
            out.into_inner(),
            b"a.txt:1:a fish\na.txt-2-a fish\n--\na.txt:7:fish\na.txt:3\na.txt\n"
        );
    }

    #[test]
    fn count_is_a_line_of_its_own() {
        for line_number in [false, true] {
            let options = Options {
                file_name: false,
                line_number,
                group_separator: false,
                only_matching: false,
            };
            let mut out = NoColor::new(Vec::new());
            let mut printer = Printer::new(&mut out, options);
            printer.begin_file(Path::new("a.txt"));
            printer.count(0).unwrap();
            printer.count(12).unwrap();
            assert_eq!(out.into_inner(), b"0\n12\n", "line_number {line_number}");
        }
    }

    #[test]
    fn count_has_the_file_name_prefix() {
        let options = Options {
            file_name: true,
            line_number: true,
            group_separator: false,
            only_matching: false,
        };
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, options);
        printer.begin_file(Path::new("b.txt"));
        printer.count(3).unwrap();
        printer.begin_file(Path::new("sub/a.txt"));
        printer.count(0).unwrap();
        assert_eq!(out.into_inner(), b"b.txt:3\nsub/a.txt:0\n");
    }

    #[test]
    fn file_name_only_is_a_line_of_its_own_with_or_without_the_prefix_option() {
        for file_name in [false, true] {
            let options = Options {
                file_name,
                line_number: true,
                group_separator: false,
                only_matching: false,
            };
            let mut out = NoColor::new(Vec::new());
            let mut printer = Printer::new(&mut out, options);
            printer.begin_file(Path::new("b.txt"));
            printer.file_name_only().unwrap();
            printer.begin_file(Path::new("sub/a.txt"));
            printer.file_name_only().unwrap();
            assert_eq!(out.into_inner(), b"b.txt\nsub/a.txt\n", "file_name {file_name}");
        }
    }

    #[test]
    #[cfg(unix)]
    fn file_name_only_is_written_with_the_bytes_it_was_given_in() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let options = Options {
            file_name: false,
            line_number: false,
            group_separator: false,
            only_matching: false,
        };
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, options);
        printer.begin_file(Path::new(OsStr::from_bytes(b"caf\xe9 \n.txt")));
        printer.file_name_only().unwrap();
        assert_eq!(out.into_inner(), b"caf\xe9 \n.txt\n");
    }

    #[test]
    #[cfg(unix)]
    fn file_name_is_written_with_the_bytes_it_was_given_in() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let path = Path::new(OsStr::from_bytes(b"caf\xe9 \n.txt"));
        assert_eq!(
            print_files(false, &[(path, b"foo\n")]),
            b"caf\xe9 \n.txt:foo\n"
        );
    }

    /// Prints the lines of each file in turn, as `print_groups` does, with
    /// the first two characters of a selected line as its part. With `hold`,
    /// every second file is printed into memory first, and all of those
    /// before anything is written, as when they are searched on other
    /// threads.
    fn print_held<W: WriteColor>(
        mut out: W,
        options: Options,
        files: &[(&str, &[(Kind, u64)])],
        hold: bool,
    ) -> W {
        fn print<W: WriteColor>(printer: &mut Printer<W>, lines: &[(Kind, u64)]) {
            for &(kind, number) in lines {
                match kind {
                    Selected => printer.selected(number, b"foo\n", &[0..2]).unwrap(),
                    Context => printer.context(number, b"bar\n", &[]).unwrap(),
                }
            }
        }

        let mut printer = Printer::new(&mut out, options);
        let holder = printer.holder(usize::MAX).unwrap();
        let mut held = Vec::new();
        for &(path, lines) in files.iter().step_by(2).filter(|_| hold) {
            let mut printer = holder.printer(Path::new(path));
            print(&mut printer, lines);
            held.push(printer.into_held());
        }
        let mut held = held.iter();
        for (number, &(path, lines)) in files.iter().enumerate() {
            if hold && number % 2 == 0 {
                printer.write_held(held.next().unwrap()).unwrap();
            } else {
                printer.begin_file(Path::new(path));
                print(&mut printer, lines);
            }
        }
        out
    }

    #[test]
    fn output_held_in_memory_is_written_as_if_it_had_been_printed_in_its_place() {
        let files: &[(&str, &[(Kind, u64)])] = &[
            ("a.txt", &[(Selected, 1), (Context, 2), (Selected, 7)]),
            ("b.txt", &[(Context, 3), (Selected, 4)]),
            ("none.txt", &[]),
            ("none.txt", &[]),
            ("c.txt", &[(Selected, 5)]),
            ("none.txt", &[]),
            ("d.txt", &[(Selected, 6), (Selected, 9)]),
            ("e.txt", &[(Context, 1)]),
            ("f.txt", &[(Selected, 2)]),
        ];
        // The files that are held come first, last, and one after another.
        for files in [files, &files[1..], &files[..8], &files[2..4], &[]] {
            for options in [
                grouped(true, true),
                grouped(false, false),
                parts_only(true, false),
                Options {
                    group_separator: false,
                    ..grouped(true, true)
                },
            ] {
                let held = print_held(NoColor::new(Vec::new()), options, files, true);
                let in_place = print_held(NoColor::new(Vec::new()), options, files, false);
                assert_eq!(
                    String::from_utf8(held.into_inner()),
                    String::from_utf8(in_place.into_inner())
                );
                let held = print_held(Ansi::new(Vec::new()), options, files, true);
                let in_place = print_held(Ansi::new(Vec::new()), options, files, false);
                assert_eq!(
                    String::from_utf8(held.into_inner()),
                    String::from_utf8(in_place.into_inner())
                );
            }
        }
        // Not by both being empty.
        let held = print_held(Ansi::new(Vec::new()), grouped(true, false), &files[..2], true);
        let prefix = |path: &str, after: &str| format!("{FILE}{path}{END}{SEPARATOR}{after}{END}");
        let selected = format!("{MATCH}fo{END}o\n");
        assert_eq!(
            String::from_utf8(held.into_inner()).unwrap(),
            [
                prefix("a.txt", ":") + &selected,
                prefix("a.txt", "-") + "bar\n",
                format!("{SEPARATOR}--{END}\n"),
                prefix("a.txt", ":") + &selected,
                format!("{SEPARATOR}--{END}\n"),
                prefix("b.txt", "-") + "bar\n",
                prefix("b.txt", ":") + &selected,
            ]
            .concat()
        );
    }

    #[test]
    fn count_and_file_name_can_be_held_and_start_no_group() {
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, grouped(true, false));
        let holder = printer.holder(usize::MAX).unwrap();
        printer.begin_file(Path::new("a.txt"));
        printer.selected(1, b"foo\n", &[]).unwrap();
        let mut held = holder.printer(Path::new("b.txt"));
        held.count(3).unwrap();
        held.file_name_only().unwrap();
        printer.write_held(&held.into_held()).unwrap();
        printer.begin_file(Path::new("c.txt"));
        printer.selected(1, b"foo\n", &[]).unwrap();
        assert_eq!(out.into_inner(), b"a.txt:foo\nb.txt:3\nb.txt\n--\nc.txt:foo\n");
    }

    #[test]
    fn printer_into_memory_wants_parts_when_the_output_does() {
        let plain = |options: Options| {
            let printer = Printer::new(NoColor::new(Vec::new()), options);
            let holder = printer.holder(usize::MAX).unwrap();
            holder.printer(Path::new("a.txt")).wants_parts()
        };
        let colored = |options: Options| {
            let printer = Printer::new(Ansi::new(Vec::new()), options);
            let holder = printer.holder(usize::MAX).unwrap();
            holder.printer(Path::new("a.txt")).wants_parts()
        };
        assert!(!plain(grouped(true, true)));
        assert!(plain(parts_only(true, true)));
        assert!(colored(grouped(true, true)));
    }

    #[test]
    fn printer_into_memory_fails_at_the_write_that_goes_over_its_limit() {
        for colored in [false, true] {
            let options = grouped(false, false);
            let holder = match colored {
                false => Printer::new(NoColor::new(Vec::new()), options).holder(8),
                true => Printer::new(Ansi::new(Vec::new()), options).holder(8),
            };
            let mut printer = holder.unwrap().printer(Path::new("a.txt"));
            printer.selected(1, b"foo\n", &[]).unwrap();
            printer.selected(2, b"bar\n", &[]).unwrap();
            assert!(printer.selected(3, b"\n", &[]).is_err());
            assert!(printer.selected(4, b"\n", &[]).is_err());
            assert_eq!(printer.into_held().bytes, b"foo\nbar\n");
        }
    }

    #[test]
    fn output_cannot_be_held_for_a_writer_that_colors_by_calls() {
        /// A writer like a Windows console.
        struct Console(NoColor<Vec<u8>>);
        impl io::Write for Console {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                self.0.write(bytes)
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        impl WriteColor for Console {
            fn supports_color(&self) -> bool {
                true
            }
            fn set_color(&mut self, _: &ColorSpec) -> io::Result<()> {
                Ok(())
            }
            fn reset(&mut self) -> io::Result<()> {
                Ok(())
            }
            fn is_synchronous(&self) -> bool {
                true
            }
        }

        let console = Console(NoColor::new(Vec::new()));
        assert!(Printer::new(console, grouped(true, true)).holder(usize::MAX).is_none());
    }
}
