# minigrep design

minigrep is a small grep-style search tool: it searches files for a regex
pattern and prints the matching lines. This file records the design decisions
and the reasons behind them. The list of features and the stages they are
built in is in `FEATURES.md`.

## Constraints

- Rust 1.75.
- The machine is offline. Only the crates already named in `Cargo.toml` are
  used, at the versions in `Cargo.lock`.
- The version pins in `Cargo.toml` (`ignore = "=0.4.23"`, `tempfile = "~3.10"`)
  stay as they are, and `cargo update` is never run. The lockfile is the only
  thing that can resolve offline.

## Default behaviour

- A folder given as a path is searched recursively. There is no `-r` flag.
- Folder search covers every file, like `grep -r`. Hidden files and
  git-ignored files are searched. Ignore rules are a later, opt-in extra.
- Files are visited in file-name order within each directory, so the output is
  the same on every run and every filesystem. Paths given on the command line
  are searched in the order given.
- Exit codes follow grep: 0 when something matched, 1 when nothing matched,
  2 on an error. If one file fails, the others are still searched and the exit
  code is 2. The one exception is `-q`, below.
- Results go to stdout and errors to stderr, with the path in the message.
  The message about a file that failed is written after the lines of the
  files before it, so the two streams read in order on a terminal.
- A file that cannot be read gets one message, `minigrep: PATH: REASON`, and
  nothing on stdout, in every mode. The reason is the operating system's
  wording. An empty path is treated like any other and is reported as a file
  that does not exist; clap's parser for paths would turn it down as wrong
  usage before anything was searched, so the paths are parsed as plain OS
  strings.
- Each line is prefixed with its file name when more than one path is given.
  As in grep, this goes by how many paths were named, not by how many could be
  read. The name is printed the way it was given, byte for byte.
- With `-v` the lines that do not match are the selected ones. Everything
  that is said of matching lines then goes for them: they are what is
  printed, what `-n` numbers and `-c` counts, and the exit code is 0 when
  there is at least one and 1 when every line matches.
- With `-c` each input gets one line holding its number of matching lines,
  also when that is 0, and no lines are printed. The line has the file-name
  prefix under the same rule as a matching line, and `-n` has no effect. A
  file that cannot be read gets its message and no count. grep prints `0` for
  a folder after the message; minigrep does not.
- With `-l` the name of each input that has a selected line is printed, once,
  on a line of its own, and nothing else. A single input is named too, and
  standard input is named `(standard input)`. An input is read only as far as
  its first selected line. `-l` wins over `-c` in either order, and `-n` has
  no effect. All of this is what grep does.
- With `-q` nothing is printed on stdout and the exit code is the result.
  The run ends at the first selected line: the rest of that input is not
  read and the inputs after it are not opened. The exit code is then 0, even
  if an input before it could not be read. That input still gets its message
  on stderr. With no selected line the exit code is 1, or 2 if an input
  failed. `-q` wins over `-l` and `-c`. All of this is what grep does.
- Standard input is searched when no path is given or the path is `-`. It can
  be mixed with files and is searched in its place among them. Where it needs
  a name, in the file-name prefix and in messages, it is `(standard input)`,
  as in grep. A file that really is named `-` is given as `./-`.
- Output is byte-exact: a matching line is printed with the bytes it has in
  the file.

## Crates

| Crate | Used for |
|---|---|
| `regex` | Matching, through `regex::bytes`. |
| `clap` (derive) | Argument parsing, `--help`, usage errors (exit code 2). |
| `walkdir` | Folder walking, until ignore rules are added. |
| `ignore` | Ignore rules, glob and file-type filters. Not used at first. |
| `termcolor` | Coloured output. |
| `anyhow` | Error context at the top level, such as the file path on I/O errors. |
| `assert_cmd`, `predicates`, `tempfile` | End-to-end tests. |

### walkdir first, ignore later

Folder walking starts on `walkdir`. `ignore` comes in at the stage where
ignore rules are added, and its walker replaces `walkdir` then.

Reasons:

- The default is to search everything. `walkdir` does that with nothing to
  switch off.
- `ignore` enables six filters by default (hidden files, `.gitignore`,
  `.ignore`, parent directories, global git excludes, `.git/info/exclude`).
  Missing one would skip files silently, which is the worst kind of bug in a
  search tool.
- The cost is one small rewrite later. `ignore` uses `walkdir` underneath, so
  symlink handling, loop detection, depth limits and sorting by file name
  behave the same after the swap.

Consequences:

- `walkdir` types stay inside the one walking function in `walk.rs`, so the
  swap stays small.
- `ignore` stays in `Cargo.toml` while unused, so the lockfile keeps it pinned.
- If include/exclude globs are added before ignore rules, they use the glob
  and file-type matchers from `ignore` on paths produced by `walkdir`.
- When ignore rules are added, the walker is switched to `ignore`'s. Its
  walker already handles nested `.gitignore` files, parent directories and
  git's exclude files; that is not rebuilt on top of `walkdir`.

## Bytes throughout

Lines are read, matched and printed as bytes (`&[u8]`), using
`regex::bytes::Regex`. They are never converted to `str` on the way through.

Reasons:

- Output stays byte-exact, which matters when it is piped into another tool.
  Converting lossily would print `U+FFFD` in place of bytes that are not valid
  UTF-8.
- Files that are not valid UTF-8 are still searched. Reading with `read_line`
  would drop every invalid line, and a match on such a line would be missed
  silently.
- Bytes have to be read anyway to detect binary files, so not converting is
  the smaller core loop.
- On valid UTF-8 the bytes regex and the str regex give the same matches.

Consequences:

- All line handling lives in one place, `search.rs`.
- Where a feature needs a real string (readable error messages, counting
  characters, truncating long lines), it converts locally with
  `String::from_utf8_lossy`.
- `.` and character classes match only valid UTF-8. A pattern that has to
  cross an invalid byte does not match unless it uses `(?-u:...)`. A pattern
  that matches elsewhere on the line still finds the line.

## Pattern syntax

A pattern is handed to the `regex` crate as it was typed, so the syntax is
that crate's. minigrep adds none of its own and translates nothing, beyond
taking a newline in the argument as the end of one pattern and the start of
the next (see "Several patterns" below). A pattern is matched against one
line at a time, without the line's `\n` or `\r\n`.

These are the parts minigrep counts on. Each has a table of cases in
`matcher.rs` and one end-to-end test.

- **Wildcard.** `.` matches any one character. A character outside ASCII is
  one character, though it is several bytes.
- **Repetition.** `*`, `+`, `?`, `{n}`, `{n,}` and `{n,m}` apply to the one
  item before them: a character, a class or a group. A `?` after any of them
  makes it lazy, which does not change which lines are selected.
- **Anchors.** `^` and `$` are the start and the end of the line. `$` matches
  before `\n` and before `\r\n`, because the line ending is taken off before
  matching. A `\r` with no `\n` after it is part of the line, also at the end
  of the file. `\b` and `\B` are a word boundary and its opposite, `\<` and
  `\>` the start and the end of a word.
- **Character classes.** `[abc]`, `[^abc]`, `[a-z]`, the Perl classes `\d`,
  `\w`, `\s` and their negations `\D`, `\W`, `\S`, the POSIX classes inside
  brackets such as `[[:alpha:]]`, and Unicode classes such as `\p{Greek}`.
  The Perl classes and `\b` follow Unicode: `\d` matches a digit of any
  script and `\w` a letter of any script. The POSIX classes are ASCII only,
  so `[[:digit:]]` matches the same as `[0-9]`.
- **Alternation.** `a|b` matches either branch. A branch is everything up to
  the `|`, so `^cat|dog$` is `^cat` or `dog$`.
- **Groups.** `(...)` makes one item of what is inside it, for alternation
  and repetition: `gr(a|e)y`, `(ab)+`. `(?:...)` and named groups select the
  same lines, since minigrep makes no use of what a group captured.

A backslash before one of these characters makes it stand for itself, as in
`a\.b`. So does putting it in a class, as in `a[.]b`, except for a `^` that
comes first in the class.

Flags can be set inside the pattern, as in `(?i)` or `(?i:...)`, and win
over the flags on the command line.

Where this differs from `grep -E`:

- There are no backreferences (`(a)\1`) and no look-around (`a(?=b)`). Both
  are reported as an invalid pattern.
- grep has no `\d`, and its `\w` and `\b` follow the locale.
- A repetition operator with nothing before it (`*a`, `+a`), an unclosed
  `a{2` and a `)` with no `(` are invalid patterns. grep takes them as plain
  text.
- `a{,2}` is an invalid pattern. It is written `a{0,2}`.
- A backslash keeps its meaning inside a class: `[\d.]` is a digit or a dot,
  and `[a\]]` is `a` or `]`.
- A misspelt POSIX class, as in `[[:alpah:]]`, or one without its outer
  brackets, as in `[:alpha:]`, is not an invalid pattern. It is read as a
  class of the characters between the brackets and matches the wrong lines.
  grep turns both down. This is an open item in `FEATURES.md`.

### Several patterns

There are two ways to give more than one pattern, both as in grep, and they
can be used together. A line of input matches when any one of the patterns
matches. This holds with and without `-F`.

- A newline in a pattern argument separates patterns. Each line of the
  argument is a pattern of its own.
- `-e PATTERN` (`--regexp`) can be given several times.

About `-e`:

- With `-e`, every argument that is not an option is a file, also one that
  comes before the `-e`. Without it, the first such argument is the pattern.
- The value of `-e` can start with `-`, as in `-e -x`. Without `-e` such a
  pattern goes after `--`, as in `minigrep -- -x file`.
- `-e=foo` searches for `foo`, because clap takes the `=` as a separator.
  grep searches for `=foo`. That pattern is written `-e =foo`.

About newlines:

- An empty line is the empty pattern, which matches every line. So an
  argument that ends in a newline, or holds two in a row, selects everything.
- A `\r` before the newline is part of its pattern.
- The two characters `\n` in a regex are an escape inside one pattern, not a
  separator. A line never holds a newline, so the escape matches nothing.
- Each pattern is a regex of its own. A group, a flag such as `(?i)`, a group
  name or a `(?x)` comment ends with its pattern.
- A regex cannot be spread over several lines with `(?x)`.

`matcher.rs` is handed the pattern arguments. It builds one
`regex::bytes::Regex` for each pattern in them and tries them in turn on a
line until one matches.

Reasons:

- A pattern that is wrong is found on its own, so the message can name it and
  the place in it.
- Joining the patterns into one regex, as `(?:a)|(?:b)`, lets one pattern
  reach into the next: a `(?x)` comment swallows the closing bracket, and a
  group name used in two patterns becomes a duplicate.
- `regex::bytes::RegexSet` would search for all the patterns in one pass, but
  it does not say where a match is, which highlighting will need. It stays a
  candidate for the speed stage.

Consequences:

- The search takes a `Matcher` from `matcher.rs`, not a `Regex`.
- A line is searched once for each pattern until one matches, so many
  patterns cost more than one. With one pattern nothing changes.
- The size limit of a regex applies to each pattern, not to all together.

### Invalid patterns

A pattern the `regex` crate turns down ends the run before any input is
read, with exit code 2 and one line on stderr that names the pattern, the
place of the mistake and the reason:

```
minigrep: invalid pattern 'ab(cd|ef' at character 3: unclosed group
minigrep: invalid pattern 'a{2' at characters 2-3: unclosed counted repetition
minigrep: invalid pattern '(?i' at the end: expected flag but got end of regex
minigrep: invalid pattern 'ba(r' on line 2 at character 3: unclosed group
minigrep: invalid pattern 'ba(r' in the 2nd -e at character 3: unclosed group
```

- The message shows only the pattern that is wrong. When `-e` was given
  more than once it says which `-e` the pattern is in, and when that
  argument holds several patterns it says which line of it. Both can come
  together, as in `in the 2nd -e on line 3 at character 1`. With one pattern
  there is neither.
- The place counts characters of the pattern as it was given, from 1. A
  character outside ASCII counts once, and so does a tab, though the message
  shows a tab as `\t`.
- A mistake that covers several characters is given as a range. `the end`
  means that something is missing after the last character.
- Only the first mistake is reported: the first pattern that is wrong, and
  the first mistake in it.
- The reason is the `regex` crate's wording.
- A pattern that is not valid UTF-8 is turned down at its first such byte.

The `regex` crate reports a syntax error only as text: a drawing of several
lines, with the pattern, a line of `^` under the mistake and the reason last.
Its error type has no position. `matcher.rs` reads the place off the line of
`^` and the reason off the last line.

Reasons:

- The drawing would be the only message of more than one line.
- The crate that has the position as numbers is `regex-syntax`. It is in the
  lockfile but not in `Cargo.toml`, and using it would mean parsing the
  pattern a second time with the same settings as `regex`.

Consequences:

- The place depends on how the drawing looks. The lockfile pins it, and the
  unit tests in `matcher.rs` fail if it changes. A drawing that does not
  look as expected gives the reason with no place, never a wrong place.
- The drawing of a pattern that holds a newline looks different. The `regex`
  crate never sees one, because each line is built on its own.
- A pattern that is too big to compile has no place: no one part of it is
  the mistake.

### Plain text with `-F`

With `-F` the pattern is plain text. Every character stands for itself, so
`a.b`, `foo(` and `*` are searched for as they are written, and no pattern
has a mistake in it. The text can be anywhere on the line, and the empty text
is on every line. A newline separates several texts, as it does patterns.

The text is escaped and built into the same `regex::bytes::Regex` as a regex
pattern is. There is no second matcher.

Reasons:

- `-i`, `-v` and every output mode work on plain text with no code of their
  own, because the search only ever sees a regex.
- `-i` folds case the way it does for a regex, also outside ASCII.
- A substring search written by hand would need `memchr`, which is not a
  direct dependency.

Consequences:

- The pattern reaches `matcher.rs` as bytes. With `-F` it need not be valid
  UTF-8: a byte that is not is searched for as that byte, so text in another
  encoding can be found. `-i` has no effect on such bytes. A regex pattern
  still has to be valid UTF-8.
- The regex size limit still applies. With `-i`, plain text of tens of
  thousands of letters outside ASCII goes over it and is reported as too big
  to compile. Without `-i` no pattern that fits on a command line does.

## Layout

One binary crate with six flat modules. There is no lib crate.

| File | Holds | Crate it owns |
|---|---|---|
| `src/main.rs` | `main() -> ExitCode`: parse arguments, call `run()`, print errors. `run()` searches the files in turn, works out the exit code and treats a broken pipe as a quiet exit. Kept thin. | `anyhow` |
| `src/cli.rs` | The clap `Args` struct, and turning it into plain option structs. | `clap` |
| `src/walk.rs` | The one function that turns the paths on the command line into a sorted stream of files to search. | `walkdir`, later `ignore` |
| `src/matcher.rs` | Building the `Matcher` from the pattern argument and flags: one `regex::bytes::Regex` for each pattern. | `regex` |
| `src/search.rs` | All line handling: reading bytes, splitting lines, stripping the line terminator, binary detection, invert, count, context. | none |
| `src/printer.rs` | Output: `path:line:text`, headings, colour, writing bytes. | `termcolor` |

Rules:

- Only `main.rs` uses `cli.rs`. The other modules take plain structs and do
  not depend on clap.
- `search.rs` takes any `BufRead`, so files, stdin and in-memory test input
  share one code path.
- `printer.rs` takes any `termcolor::WriteColor`, so tests can write into a
  buffer.
- `search.rs` calls the printer directly. There is no trait between them until
  a second kind of output exists.
- `search.rs` never sees a path. `main.rs` tells the printer which file the
  next lines come from, with `begin_file`.
- All six module files exist from the start. A module stays empty until the
  stage that needs it.

### Why no lib crate

- Tests do not need one. Unit tests sit inside each module, and end-to-end
  tests run the real binary.
- In a lib, a `pub` item is never reported as unused. In a binary, the
  compiler says when a function stops being called.
- A lib would add a public API to maintain with nobody consuming it.

A lib becomes worth it for benchmarks, a second binary, or tests that call the
search in-process. With `main.rs` kept thin, adding one means moving the `mod`
lines into a `lib.rs`.

## Written by hand

- **The search loop.** It is the core of the tool, and the crates ripgrep uses
  for it are not available.
- **Exit codes.** Returning `anyhow::Result` from `main` would exit 1 on an
  error, which collides with "no match". `main` returns an `ExitCode` and calls
  a `run()` that returns `anyhow::Result<ExitCode>`. An `Err` is an error that
  ends the run, such as an invalid pattern or a failed write. A file that
  cannot be read does not end the run: `run()` reports it, carries on with the
  next file and returns exit code 2 at the end.
- **Terminal detection.** `termcolor`'s automatic mode respects `NO_COLOR` and
  `TERM=dumb` but does not check whether stdout is a terminal.
  `std::io::IsTerminal` does that.
- **Broken pipes.** `minigrep foo | head` exits quietly. All output goes
  through one locked writer, and a broken-pipe error ends the run. The exit
  code is 0, because a line had matched or nothing would have been written.
  With `-c` the line that could not be written may be a count of 0; the exit
  code is 0 then too, so that there is one rule for a closed pipe. It is 2 if
  a file had already failed by then.
  grep is killed by `SIGPIPE` instead, which Rust can only restore through
  `libc`.
- **Binary detection.** A NUL byte in the first chunk read marks a file as
  binary.
- **Line splitting.** `read_until(b'\n', ...)` into a reused buffer. `memchr`
  and `bstr` are not direct dependencies.

## Testing

### Unit tests, inside the modules

Unit tests never touch the disk and never start a process.

- `search.rs` has the most: last line without a newline, CRLF, empty file,
  line numbers, invert, count, binary detection, invalid bytes passing
  through, and the context cases (overlapping windows, adjacent matches, start
  and end of file, the `--` separator). Input is in-memory bytes.
- `printer.rs`: with and without file name and line numbers, several matches
  on one line. `termcolor::NoColor<Vec<u8>>` gives plain output and
  `termcolor::Ansi<Vec<u8>>` gives the exact escape bytes.
- `matcher.rs`: a table of flag-to-behaviour cases, a table of cases for each
  part of the pattern syntax, what matches on a line that is not valid UTF-8,
  invalid patterns returning their place and reason, several patterns in
  one argument, and plain text with `-F`: each special character taken as
  itself, with `-i`, and with bytes that are not valid UTF-8.
- `cli.rs`: clap's `debug_assert()` on the argument definition, and a few
  `try_parse_from` cases for defaults and conflicting flags.
- `walk.rs` and `main.rs` have no unit tests. They are covered end to end.

### End-to-end tests, running the binary

These cover what only a real process can show. Each user-visible behaviour
gets one test; combinations stay in the unit tests.

- Exit codes 0, 1 and 2, including exit 2 when one file fails and the others
  are searched.
- stdout and stderr separation.
- Stdin, with no path and with `-`.
- One smoke test per flag, proving it is wired from the command line to the
  output.
- One test per part of the pattern syntax, proving the pattern reaches the
  regex the way it was typed.
- Folder search: recursion, hidden files included, a file given directly,
  file-name prefixes, sorted order. These tests stay unchanged through the
  `walkdir` to `ignore` swap.
- Colour: no escapes when piped, escapes with `--color=always`, none with
  `NO_COLOR`.
- Byte-exact output for a file with invalid UTF-8, compared as `&[u8]`. The
  `predicates` string checks only work on valid UTF-8.
- Broken pipe: one test that closes stdout early, written with `std::process`
  because `assert_cmd` always reads all output.

### Layout of `tests/`

```
tests/cli/
  main.rs      only `mod` lines
  util.rs      temp dir and command helpers
  basic.rs     pattern, file, stdin, exit codes
  errors.rs
  flags.rs
  walk.rs
  context.rs
  color.rs
  bytes.rs
```

- `tests/cli/main.rs` makes this one test crate named `cli`, so there is one
  binary to link and the helpers are shared without unused-code warnings.
  `main.rs`, `util.rs` and `basic.rs` come first; each other file is added
  when its feature area arrives.
- Run one area with `cargo test --offline --test cli context::`.
- Each test writes its own fixtures, as short inline content, into its own
  temp dir. There are no checked-in sample files.
- Temp dirs are created with
  `tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR"))`, which is `target/tmp`.
  The default location is `/tmp`, which the repo rules forbid. Cargo sets that
  variable only for tests under `tests/`.
- Each command runs with the temp dir as its working directory, so paths in
  the output are short and stable.
- Commands are built with the `cargo_bin_cmd!` macro. `Command::cargo_bin` is
  deprecated in this `assert_cmd` version.

### Not covered by tests

Turning colour on because stdout is a real terminal. There is no pty crate, so
tests only see piped output.

## What minigrep won't do

- **UTF-16 or other encodings.** There is no encoding crate. Files are
  searched as the bytes they contain, so only UTF-8 and ASCII-compatible text
  matches as expected.
- **Backreferences and look-around in patterns.** The `regex` crate has
  neither.
- **JSON output.** There is no `serde_json`.
- **A library API.** minigrep is a binary only.
- **Crates beyond `Cargo.toml`.** This includes `memchr` and `bstr`, even
  though both are in the lockfile as transitive dependencies.
- **Skipping hidden or git-ignored files by default.**

## Not decided yet

- What is printed for a file detected as binary.
- Whether symlinks are followed during folder search.
- Whether search becomes parallel, and how. Search is single-threaded until
  the speed stage, and parallel search is looked at there. The walker is still
  `walkdir` at that stage, which has no parallel walker, so it would mean
  worker threads from the standard library fed by the single-threaded walk.
  `ignore`'s parallel walker only becomes an option after the walker swap.
  Either way the output order must not change.
