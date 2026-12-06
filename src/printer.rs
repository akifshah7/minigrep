//! Output formatting and colour.

use std::io;
use std::path::Path;

use termcolor::WriteColor;

pub struct Options {
    /// Print the name of the file before each line.
    pub file_name: bool,
    pub line_number: bool,
}

pub struct Printer<W> {
    out: W,
    options: Options,
    /// The name of the file being searched, as the bytes it was given in.
    file_name: Vec<u8>,
}

impl<W: WriteColor> Printer<W> {
    pub fn new(out: W, options: Options) -> Self {
        Printer {
            out,
            options,
            file_name: Vec::new(),
        }
    }

    /// Names the file that the lines printed from here on come from.
    pub fn begin_file(&mut self, path: &Path) {
        self.file_name.clear();
        self.file_name
            .extend_from_slice(path.as_os_str().as_encoded_bytes());
    }

    /// Writes one selected line. `line` holds the bytes read from the input,
    /// with the line ending if there was one; a line without one gets `\n`.
    pub fn selected(&mut self, number: u64, line: &[u8]) -> io::Result<()> {
        self.file_name_prefix()?;
        if self.options.line_number {
            write!(self.out, "{number}:")?;
        }
        self.out.write_all(line)?;
        if !line.ends_with(b"\n") {
            self.out.write_all(b"\n")?;
        }
        Ok(())
    }

    /// Writes how many lines of the current file were selected.
    pub fn count(&mut self, selected: u64) -> io::Result<()> {
        self.file_name_prefix()?;
        writeln!(self.out, "{selected}")
    }

    /// Writes the name of the current file on a line of its own, whether or
    /// not lines get the file name as a prefix.
    pub fn file_name_only(&mut self) -> io::Result<()> {
        self.out.write_all(&self.file_name)?;
        self.out.write_all(b"\n")
    }

    fn file_name_prefix(&mut self) -> io::Result<()> {
        if self.options.file_name {
            self.out.write_all(&self.file_name)?;
            self.out.write_all(b":")?;
        }
        Ok(())
    }

    /// Sends everything written so far on to the output.
    pub fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use termcolor::NoColor;

    fn print(line_number: bool, lines: &[(u64, &[u8])]) -> Vec<u8> {
        let options = Options {
            file_name: false,
            line_number,
        };
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, options);
        for &(number, line) in lines {
            printer.selected(number, line).unwrap();
        }
        out.into_inner()
    }

    /// Prints one line from each file, as line 5.
    fn print_files(line_number: bool, files: &[(&Path, &[u8])]) -> Vec<u8> {
        let options = Options {
            file_name: true,
            line_number,
        };
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, options);
        for &(path, line) in files {
            printer.begin_file(path);
            printer.selected(5, line).unwrap();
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
        };
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, options);
        printer.begin_file(Path::new("a.txt"));
        printer.selected(1, b"foo\n").unwrap();
        assert_eq!(out.into_inner(), b"foo\n");
    }

    #[test]
    fn count_is_a_line_of_its_own() {
        for line_number in [false, true] {
            let options = Options {
                file_name: false,
                line_number,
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
}
