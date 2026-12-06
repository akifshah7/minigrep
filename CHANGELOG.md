# Changelog

Changes to minigrep, newest first.

## Unreleased

### Inputs and output modes (2026-12-06)

Stage 2 of `FEATURES.md`, and `-v` from stage 3.

#### Added

- Several files can be searched at once: `minigrep PATTERN FILE...` searches
  them in the order given. When more than one file is named, each printed line
  is prefixed with its file name, as in `a.txt:one fish`, or `a.txt:3:one fish`
  with `-n`. The name is printed the way it was given, byte for byte. With one
  file there is no prefix.
- Standard input is searched when no file is given, as in
  `cat a.txt | minigrep fish`, and wherever `-` is given as a file. Where it
  needs a name it is `(standard input)`, as in grep. A file that really is
  named `-` can be given as `./-`.
- `-c` / `--count` prints the number of matching lines in place of the lines,
  one count for each file, also when it is 0. When more than one file is
  named the count has the file-name prefix, as in `a.txt:2`.
- `-l` / `--files-with-matches` prints only the names of the files that have
  a match, one on each line. A single file is named too. A file is read only
  as far as its first match.
- `-q` / `--quiet` / `--silent` prints nothing and only sets the exit code.
  The run ends at the first match: the rest of that file is not read and the
  files after it are not opened. As in grep, a match gives exit code 0 even
  if a file before it could not be read; that file is still reported on
  stderr.
- `-v` / `--invert-match` selects the lines that do not match. They are the
  lines that are printed, numbered by `-n`, counted by `-c`, and looked for by
  `-l` and `-q`, and the exit code is 0 when there is at least one.
- When several of them are given, `-q` wins over `-l`, and `-l` over `-c`, in
  any order. `-n` has no effect with any of the three.
- A file that cannot be read is reported on stderr, the files after it are
  still searched, and the exit code is 2. The message is the same in every
  mode, and nothing is printed on stdout for that file, not even a count:
  `minigrep: missing.txt: No such file or directory`,
  `minigrep: locked.txt: Permission denied` for a file without read
  permission, and `minigrep: folder: Is a directory` for a folder.
- The message about a file that cannot be read is written after the lines of
  the files before it, so that output and messages read in order on a
  terminal.
- Unit and end-to-end tests for all of the above. The end-to-end tests run
  every kind of unreadable file through every mode.

#### Changed

- `minigrep PATTERN` with no file is no longer wrong usage: it searches
  standard input, and waits for input when run in a terminal, as grep does.
  The usage line is now `minigrep [OPTIONS] <PATTERN> [FILE]...`, and
  `missing argument <PATTERN>` is the only missing-argument message left.
- A closed output pipe ends the run with exit code 2, not 0, if a file had
  already failed.

#### Fixed

- An empty file name, as in `minigrep fish a.txt ""`, was turned down as wrong
  usage and nothing was searched. It is now reported as a file that does not
  exist, `minigrep: : No such file or directory`, and the other files are
  still searched, as in grep.

### Core search

#### Added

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
  `minigrep: missing argument <PATTERN>; try 'minigrep --help'`, and exits 2.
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
