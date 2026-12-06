//! Output formatting and colour.

use std::io;

use termcolor::WriteColor;

pub struct Options {
    pub line_number: bool,
}

pub struct Printer<W> {
    out: W,
    options: Options,
}

impl<W: WriteColor> Printer<W> {
    pub fn new(out: W, options: Options) -> Self {
        Printer { out, options }
    }

    /// Writes one matching line. `line` holds the bytes read from the input,
    /// with the line ending if there was one; a line without one gets `\n`.
    pub fn matched(&mut self, number: u64, line: &[u8]) -> io::Result<()> {
        if self.options.line_number {
            write!(self.out, "{number}:")?;
        }
        self.out.write_all(line)?;
        if !line.ends_with(b"\n") {
            self.out.write_all(b"\n")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use termcolor::NoColor;

    fn print(line_number: bool, lines: &[(u64, &[u8])]) -> Vec<u8> {
        let mut out = NoColor::new(Vec::new());
        let mut printer = Printer::new(&mut out, Options { line_number });
        for &(number, line) in lines {
            printer.matched(number, line).unwrap();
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
}
