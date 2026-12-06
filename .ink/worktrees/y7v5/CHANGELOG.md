# Changelog

Changes to minigrep, newest first.

## Unreleased

### Added

- `minigrep PATTERN FILE` prints the lines of one file that match the regex
  pattern.
- A matching line is printed with the exact bytes it has in the file, including
  bytes that are not valid UTF-8 and a `\r\n` ending. A last line with no line
  ending is searched too and printed with `\n` added.
- `-n` / `--line-number` prefixes each printed line with its line number.
- `-i` / `--ignore-case` ignores case when matching.
- Exit codes follow grep: 0 when something matched, 1 when nothing matched,
  2 on an error.
- Every failure prints one line on stderr that says what went wrong and names
  the file or pattern, such as
  `minigrep: notes.txt: No such file or directory` or
  `minigrep: invalid pattern 'fi(sh': unclosed group`.
  A newline or other control character in the file name or pattern is shown
  escaped, so the message stays on one line.
- Output that cannot be written, such as on a full disk, is reported as
  `minigrep: write error: ...` with exit code 2.
- `--help` and `-h` print the usage. Wrong usage prints one line on stderr
  that points at `--help`, such as
  `minigrep: missing argument <FILE>; try 'minigrep --help'`, and exits 2.
- A flag given more than once is accepted, as grep does.
- A closed output pipe, as in `minigrep foo file | head`, ends the run with no
  message and exit code 0.
- `DESIGN.md`, recording the design decisions and the reasons behind them.
- `FEATURES.md`, the checklist of planned features in seven stages.
- The six-module skeleton in `src/`: `main.rs`, `cli.rs`, `walk.rs`,
  `matcher.rs`, `search.rs` and `printer.rs`. Only `walk.rs` is still empty.
- Unit tests in `cli.rs`, `matcher.rs`, `printer.rs` and `search.rs`, and
  end-to-end tests in `tests/cli`: `basic.rs`, `bytes.rs`, `errors.rs` and
  `flags.rs`.
- The end-to-end test crate in `tests/cli`, with its temp-dir and command
  helpers.
