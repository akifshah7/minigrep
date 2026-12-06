# Changelog

Changes to minigrep, newest first.

## Unreleased

### Patterns (2026-12-06)

Stage 3 of `FEATURES.md`, apart from `-w`. `-i` and `-v` were there already.

#### Added

- `-F` / `--fixed-strings` takes the pattern as plain text, not as a regex.
  Every character stands for itself, so `minigrep -F 'a.b'` finds `a.b` and
  not `axb`, and `foo(` or a lone `*`, which are not valid regexes, are
  searched for as they are written. The text can be anywhere on the line.
- With `-F` the pattern can hold bytes that are not valid UTF-8, and they are
  searched for as they are, so text in another encoding can be found. Without
  `-F` such a pattern is still an invalid pattern.
- `-e PATTERN` / `--regexp PATTERN` gives a pattern, and can be given several
  times: `minigrep -e fish -e cat a.txt` finds the lines with `fish` or
  `cat`.
- With `-e`, every argument that is not an option is a file, as in grep, so
  the usage is `minigrep [OPTIONS] -e <PATTERN>... [FILE]...`. With no file,
  standard input is searched.
- `-e` takes a pattern that starts with `-`: `minigrep -e -x a.txt` searches
  for `-x`. Without `-e` that is still written `minigrep -- -x a.txt`.
- `-F`, `-e` and patterns on several lines work together and with every
  other flag: `-i` ignores case in each pattern, `-v` selects the lines that
  match none of them, and `-n`, `-c`, `-l` and `-q` behave as they do for one
  regex.
- A `Pattern syntax` section in `DESIGN.md`. It sets out the parts of the
  regex syntax minigrep counts on (wildcard, repetition, anchors, character
  classes, alternation and groups) and where they differ from `grep -E`, and
  has a part each on several patterns, invalid patterns and plain text with
  `-F`. Backreferences and look-around are listed as things minigrep won't
  do.
- Unit tests in `matcher.rs`: a table of cases for each part of the pattern
  syntax, what `.` and classes match on a line that is not valid UTF-8, the
  place and reason for each kind of invalid pattern, several patterns, and
  plain text. More unit tests in `cli.rs` and `search.rs`.
- End-to-end tests: one for each part of the pattern syntax in `basic.rs`,
  `-F` and `-e` in `flags.rs`, pattern errors in `errors.rs`, and patterns
  and lines that are not valid UTF-8 in `bytes.rs`.

#### Changed

- A newline in the pattern now separates several patterns, as in grep. Each
  line of the argument is a pattern of its own, and a line of input is
  selected when it matches any one of them, so
  `minigrep "$(printf 'fish\ncat')" a.txt` finds the lines with `fish` or
  `cat`. It is the same with `-F` and inside the value of an `-e`. Before,
  such a pattern was accepted and matched nothing.
- As in grep, an empty line is the empty pattern and matches every line, so a
  pattern that ends in a newline selects everything.
- The message for an invalid pattern now says where the mistake is, between
  the pattern and the reason. It is still one line after `minigrep: `, with
  exit code 2:
  `invalid pattern 'a(' at character 2: unclosed group`,
  `invalid pattern '[abc' at character 1: unclosed character class`,
  `invalid pattern 'a{2' at characters 2-3: unclosed counted repetition`,
  `invalid pattern '\1' at characters 1-2: backreferences are not supported`.
  The place counts characters of the pattern from 1. A mistake that covers
  several characters is given as a range, and `at the end` means that
  something is missing after the last character.
- When there are several patterns, the message shows only the one that is
  wrong, and says which `-e` it is in and which line of that argument:
  `invalid pattern 'ba(r' on line 2 at character 3: unclosed group`,
  `invalid pattern 'ba(r' in the 2nd -e at character 3: unclosed group`,
  `invalid pattern 'ba(r' in the 2nd -e on line 3 at character 3: ...`.
  Before, a pattern with a newline was shown whole, with the newline
  escaped.
- A pattern that is not valid UTF-8 is reported with the place of its first
  such byte, as in `at character 3: not valid UTF-8` for the bytes
  `fi\xffsh`. A pattern that is too big to compile is reported as before,
  with no place.
- `--help` shows both forms of the usage, and says of `<PATTERN>` that it is
  a regex, or plain text with `-F`, and what a newline in it does.

#### Fixed

- A `\r` at the very end of a file, with no `\n` after it, was taken off the
  line before matching as if it were a line ending, so `fish$` matched
  `one fish\r` and `fish\r$` did not. It is now part of the line, like a `\r`
  anywhere else that is not followed by `\n`.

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
