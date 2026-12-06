# Changelog

Changes to minigrep, newest first.

## Unreleased

### A round of bugs, checked against grep (2026-12-06)

No new features. Each report was first run in minigrep and in grep 3.11
side by side. One was a difference that is now gone, two are differences
that are left open, and the rest were no difference at all.

#### Changed

- The `\r` of a line that ends in `\r\n` is now part of the line when it is
  matched, as in grep. It was taken off with the `\n`, so `$` matched before
  `\r\n`: `minigrep 'name$'` on a file with the line `name\r\n` printed the
  line with exit code 0, where grep prints nothing with exit code 1. Now
  minigrep does the same as grep. This goes back on what `DESIGN.md` said
  before, that the line ending is taken off whichever it is.
- What follows from it, all as in grep:
  - A pattern has to allow for the `\r` to match at the end of such a line:
    `name\r$`, `name.$`, `name\s$`, or `name\r?$` for both kinds of file.
  - `^$` no longer matches a line that is only `\r\n`.
  - `-v` and `-c` go by the same lines: `-v 'name$'` now selects that line.
  - With `-o`, a part that reaches the `\r` is printed with it, so `.+`
    prints `name\r`. A part that stops before it, as for `name`, is printed
    as before. In colour such a part has the `\r` inside the colour.
- A line is printed with the bytes it has, as before, and a pattern with no
  `$` and nothing that can match a `\r` selects the lines it did.
- `DESIGN.md` has a section "Lines that end in `\r\n`" under "Pattern
  syntax", and no longer lists the `\r` under where `-o` differs from grep.
- Tests in `search.rs` and `tests/cli/bytes.rs` that held the old rule now
  hold this one, with new cases for the `\r` being matched, `-v`, `-c` and
  `-o`.
- `FEATURES.md` words the item about `\r` in stage 1 to say this. No item
  that was open is ticked: nothing else changed in the code.

#### Found and left open

New items in `FEATURES.md`. Nothing was changed for them.

- `-A=1`, `-B=1`, `-C=1` and `-m=1` are taken as 1, where grep takes `=1`
  as the value and turns it down with exit code 2. It is the same thing as
  `-e=foo` searching for `foo`, which stage 3 already had open and which
  stays open: clap takes a `=` after a short option as a separator. The
  new item stands next to that one.
- Slashes in a row at the end of a folder given with `-r` are all printed:
  `minigrep -r fish .//` prints `.//a.txt`, where grep prints `./a.txt`.
  The item is in stage 4.

#### Checked, and as in grep

Nothing was changed for these. In each, minigrep and grep 3.11 gave the
same output and exit code.

- `minigrep -rn regex .` prints its paths with `./`, as in `./src/cli.rs`.
  It is `-r` with no path that prints them without.
- `-o 'x*'` prints no blank lines: an empty match prints nothing.
- A last line with no `\n` is printed with one, also before the lines of
  the next file.
- With `-A`, `-B` or `-C` a `--` comes between the lines of two files.
- `binary file matches` goes to stderr with exit code 0, also for each
  file of `-r --binary`. grep printed it on stdout before version 3.5.

### `-NUM` for context (2026-12-06)

An item of stage 5 of `FEATURES.md` that was left open when the context
flags went in.

#### Added

- `-NUM` is short for `-C NUM`, as in grep: `minigrep -2 fish pond.txt`
  prints the two lines before and after each selected line. Before, it was
  wrong usage.
- It is `-C` in everything. `-A` and `-B` win over it, each for its own
  side, and of `-2` and `-C 3` the one that comes last counts.
- The digits can stand among other short options, as in `-2n` and `-n2`.
  Digits in a row are one number, so `-12` is twelve lines. Digits that
  something stands between are two, and the last counts.
- A `-2` that is the value of an option is that value: `-e -2` searches for
  `-2`, and `-A -2` is still wrong usage. After `--` it is the pattern or
  a file, as in `minigrep -- -2 a.txt`.
- Unit tests in `cli.rs` and end-to-end tests in `context.rs`.

#### Changed

- `cli.rs` writes each `-NUM` out as `--context=NUM` before clap parses
  the arguments, since clap cannot declare such an option. It asks clap's
  description of the command line which options take a value.
- `--help` names `-NUM` under `-C`.
- `FEATURES.md` has every item of stage 5 that works ticked, with `-o` and
  `-m` added to the stage. It lists what the stage leaves open: `--heading`,
  standard input left at the right line after `-m`, the longest match of
  an alternation for `-o` and colour, `--group-separator` and
  `--no-group-separator`, `-NUM` in an argument that is not valid UTF-8, an
  empty `NO_COLOR`, `GREP_COLORS`, and a test of colour on a terminal.

### Colour (2026-12-06)

The colour items of stage 5 of `FEATURES.md`.

#### Added

- The output is coloured when it goes to a terminal, with grep's colours:
  the parts of a line that match in bold red, file names in magenta, line
  numbers in green, and in cyan the `:` or `-` after them and the `--`
  between groups. Output to a pipe or a file is not coloured.
- `--color=WHEN` says when to colour: `auto`, which is the default and
  what `--color` alone means, `always` or `never`. `--colour` is the same
  flag. `minigrep --color=always fish pond.txt | less -R` keeps the colours
  through a pipe.
- With `auto`, a terminal is not coloured when `NO_COLOR` is set, to
  anything, or when `TERM` is `dumb` or not set. `always` colours whatever
  the environment says.
- A context line has its prefix coloured and its text not, since it does
  not match.
- With `-v` the selected lines do not match, so their text has no colour.
  With `-v` and context, the parts that match are coloured on the context
  lines. This is what grep does.
- With `-o` each part is printed in bold red after a coloured prefix.
- With `-c` and `-l` the file name is coloured. A count and a message on
  stderr never are.
- A `--color` value that is not one of the three is wrong usage, with exit
  code 2:
  `minigrep: invalid value 'sometimes' for '--color[=<WHEN>]' [possible values: auto, always, never]; try 'minigrep --help'`.
- A `Colour` section in `DESIGN.md`: when the output is coloured, what
  each piece is coloured with, the rule for context lines, `-v` and `-o`,
  and where minigrep differs from grep. grep colours nothing without
  `--color`, writes other escapes for the same colours, knows no
  `NO_COLOR`, and reads `GREP_COLORS`, which minigrep does not.
- End-to-end tests in the new `tests/cli/color.rs`, and unit tests with
  the exact escapes in `printer.rs`, for which lines get coloured parts in
  `search.rs` and for the flag in `cli.rs`.

#### Changed

- `-o` is now an option of the printer, not of the search. The printer
  says whether it wants the parts of a line that match, for `-o` or to
  colour them, and `search.rs` finds them only then. With colour off and no
  `-o` a line is searched once, as before.
- `printer.rs` takes the parts with each line, in `selected` and `context`.
  It makes the printer for standard output, on `termcolor`'s buffered
  writer, and `main.rs` no longer names `termcolor`.
- `--help` lists `--color`.

### A limit on the selected lines (2026-12-06)

`-m`, which was not in the plan. It is listed under stage 5 of
`FEATURES.md`.

#### Added

- `-m NUM` / `--max-count NUM` stops reading an input once NUM of its lines
  have been selected: `minigrep -m 2 -n fish pond.txt` prints `3:one fish`
  and `8:two fish` and does not read on. Each file, each file under a
  folder and standard input has a limit of its own.
- With `-A` or `-C`, the lines after the last selected line are still
  printed, and the input is read as far as the last of them. As in grep
  they are context lines whatever is on them: a line that matches is
  printed with `-`, as in `9-red fish`, and does not start the count of
  lines after it again.
- With `-c` the count is of the lines selected up to the limit, so it is
  never above NUM.
- With `-v` the search stops after NUM lines that do not match, and `-c`
  counts those.
- With `-o` every part of the last selected line is printed. `-l` and `-q`
  are not changed by a NUM of 1 or more.
- As in grep, `-m 0` ends the run at once with exit code 1, before any
  input is opened: nothing is printed, also no count with `-c`, and a file
  that does not exist is not reported. A pattern or glob that cannot be
  used is still reported, where grep says nothing.
- A NUM below 0 is no limit, as grep's manual has it, so `-m -1` takes back
  an `-m` given earlier. So is a NUM too big to hold. A NUM that is not a
  whole number is wrong usage, with exit code 2:
  `minigrep: invalid value 'x' for '--max-count <NUM>': not a number of lines; try 'minigrep --help'`.
- An `A limit on the selected lines` section in `DESIGN.md`, with the lines
  after the last selected line, the special values of NUM and where
  minigrep differs from grep.
- Unit tests in `search.rs` and `cli.rs`, and end-to-end tests in
  `flags.rs` and `context.rs`.

#### Changed

- `search()` in `search.rs` takes the limit as an option, and stops reading
  when it is reached.
- `--help` lists `-m`.

### Only the matching parts (2026-12-06)

`-o`, which was not in the plan. It is listed under stage 5 of
`FEATURES.md`.

#### Added

- `-o` / `--only-matching` prints only the parts of each line that match,
  each on a line of its own: `minigrep -o '[a-z]+ fish'` prints `one fish`
  and `two fish` for the line `one fish, two fish`.
- Each part has the file name and line number its line would have, as in
  `a.txt:1:one fish` and `a.txt:1:two fish`.
- The parts of a line are found from left to right and do not overlap. A
  part is never empty: a line that matches without any text, as every line
  does for `x*` or the empty pattern, is selected and prints nothing.
- A part is printed with the bytes it has in the file, followed by `\n`,
  also when its line ends in `\r\n`.
- With several patterns the part that starts first on the line is printed,
  and of the parts that start at the same place the longest, as in grep:
  `-e fish -e 'red fish'` prints `red fish`, in either order.
- `-i` and `-F` work with `-o`. With `-c`, `-l` and `-q` it changes nothing,
  and the exit code is as without it. No part of a binary line is printed.
- With `-v`, `-o` prints nothing, since a selected line is one that does not
  match. The exit code still goes by the selected lines. This is what grep
  does.
- With `-A`, `-B` or `-C`, `-o` prints nothing of the context lines, which
  do not match, and keeps the `--` between groups where it would be without
  `-o`. With `-v` and context together, the parts that match of the context
  lines are printed, with `-` in the prefix. This is what grep 3.11 does,
  though its manual says the context flags have no effect with `-o`.
- An `Only the matching parts` section in `DESIGN.md`, with the one rule
  for `-v` and context, and where a part differs from grep's: within one
  pattern an alternation gives the first branch that matches, so `a|ab`
  prints `a` of `ab`, where grep prints `ab`.
- Unit tests for the parts of a line in `matcher.rs`, and for `-o` in
  `search.rs`, `printer.rs` and `cli.rs`. End-to-end tests in `flags.rs`,
  `context.rs` and `bytes.rs`.

#### Changed

- The `Matcher` in `matcher.rs` can say which parts of a line match, not
  only whether it does.
- `printer.rs` can write the parts of a line. A line with no parts still
  counts as a line for where the `--` goes.
- `--help` lists `-o`.

### Context lines (2026-12-06)

The context flags of stage 5 of `FEATURES.md`.

#### Added

- `-A NUM` / `--after-context NUM` prints the NUM lines after each selected
  line with it, `-B NUM` / `--before-context NUM` the NUM lines before it,
  and `-C NUM` / `--context NUM` both. The output is grep's:
  `minigrep -n -C 1 fish pond.txt` prints `2-mud`, `3:one fish`, `4-frog`.
- A line printed for being near a selected line has `-` where a selected
  line has `:`, after the file name and after the line number, as in
  `pond.txt-2-mud` next to `pond.txt:3:one fish`. It is printed with the
  bytes it has in the file, like a selected line.
- A line of `--` comes between two groups of lines that are not next to each
  other in the file. Groups that touch or overlap are printed as one, with
  each line once and no `--`. A selected line in the context of another is
  printed as a selected line.
- `--` also comes between the groups of two files, as in grep, and never
  before the first group or after the last.
- Context ends at the start and the end of a file. With `-v` the context
  lines are the ones that match. The flags work on standard input and under
  a folder with `-r`, and change nothing with `-c`, `-l` and `-q`.
- `-A` and `-B` win over `-C`, each for its own side and in any order, as in
  grep: `-C 2 -A 0` prints two lines before and none after.
- As in grep, a context of 0 lines, as in `-A 0`, prints `--` wherever lines
  were left out between two selected lines.
- A NUM that is not a whole number is wrong usage, with exit code 2:
  `minigrep: invalid value 'x' for '--after-context <NUM>': not a number of lines; try 'minigrep --help'`.
  A NUM too big to hold stands for every line there is, as in grep.
- No line of a binary file is printed as context. In a file that turns
  binary after its first chunk, context ends before the first line with a
  NUL, and the lines before a selected line in the binary part are not
  printed.
- A `Context lines` section in `DESIGN.md`: what a group is, the flags,
  binary input, where minigrep differs from grep, and how the work is split
  between `search.rs` and `printer.rs`.
- End-to-end tests in the new `tests/cli/context.rs`, and unit tests for the
  context cases in `search.rs`, for the prefixes and the `--` in
  `printer.rs` and for the flags in `cli.rs`.

#### Changed

- `search.rs` holds on to the last NUM lines it has not printed when `-B`
  or `-C` is given, and tells the printer of each line whether it is
  selected or context. With none of the flags nothing is held.
- `printer.rs` writes the `--`. It goes by the number of the line it wrote
  last, so it has to be handed the lines of a file in order.
- `--help` lists the three flags.

### Searching folders (2026-12-06)

Stage 4 of `FEATURES.md`, with the file-name globs brought forward from
stage 7. What is still open is listed there.

#### Added

- `-r` / `--recursive` searches the files under a folder given as a path, to
  any depth: `minigrep -r fish notes` prints `notes/a.txt:one fish` and
  `notes/2024/b.txt:red fish`. Without `-r` a folder is still reported as
  `Is a directory`.
- `-r` with no path searches the working directory, as in grep, and standard
  input is not read. The paths are printed without `./`, as in
  `a.txt:one fish`.
- Under a folder the files are searched in file-name order, so the output is
  the same on every run and every file system. The names are compared as
  bytes, one folder at a time: capitals come before small letters, and the
  files in a folder `b` come where `b` does among its neighbours, before
  `b.txt`.
- Files, folders and `-` can be mixed, and are searched in the order given. A
  path that is not a folder is searched with `-r` as it is without.
- Each line from a folder is prefixed with the path of its file, also when
  the folder is the only path and holds one file. The path is the folder as
  it was given with the way down to the file added: `./notes/a.txt` for
  `./notes`.
- A folder that cannot be read is reported like a file that cannot be read,
  as in `minigrep: notes/private: Permission denied`. The rest of the tree is
  searched and the exit code is 2.
- `-n`, `-i`, `-v`, `-c`, `-l`, `-q`, `-F` and `-e` work under a folder as
  they do for files. `-c` prints a count for each file that is searched and
  none for the folder, and `-q` ends the walk at the first selected line.

What a folder search leaves out. In each case a file that is named on the
command line is searched all the same, and nothing is printed for a file
that is left out, in any mode:

- Hidden files and folders: the ones whose name starts with a dot, such as
  `.git` and `.env`. A hidden folder is not read at all. `--hidden` makes
  `-r` search them too. `minigrep -r fish .git` searches `.git` without it,
  and leaves out the hidden entries under it.
- Binary files, which are passed over without a message. `--binary` makes
  `-r` search them and report the ones that match as `binary file matches`,
  as it does for a file that is named. A file that turns binary after its
  first chunk is searched up to its first line with a NUL in it, and the
  lines selected before that are printed.
- Files that the globs leave out. `--include GLOB` searches only the files
  whose name matches, as in `--include '*.rs'`, and `--exclude GLOB` leaves
  out the ones whose name does, as in `--exclude '*.lock'`. Both can be
  given several times and together. A file is searched when its name
  matches at least one `--include`, if there is any, and no `--exclude`, in
  whatever order the flags come.
- Symlinks. One that is named on the command line is followed, to a file or
  to a folder. One that is found under a folder is not, as in `grep -r`.
- FIFOs, sockets and devices, since reading one can block for ever.

Git-ignored files are searched, and so is build output in a folder such as
`target`, which is not hidden. Without `-r`, `--hidden`, `--binary`,
`--include` and `--exclude` change nothing.

About the globs:

- A glob is tried on the name of a file, not on its path, and has to match
  the whole name. It is not tried on folders: a folder is gone into whatever
  its name is.
- `*` is any run of characters, `?` any one byte, `[abc]` and `[a-z]` a
  class, `[!abc]` its opposite, and `{rs,toml}` a choice. A backslash makes
  the next character stand for itself. Capitals and small letters are told
  apart.
- A glob that cannot be used ends the run with exit code 2 before any input
  is read:
  `minigrep: invalid glob '[ab' for --include: unclosed character class; missing ']'`.
  An empty glob and a glob with a `/` in it are turned down in the same way,
  since neither can match the name of a file.

Documents and tests:

- A `Searching folders` section in `DESIGN.md`, with parts on the order,
  hidden files, file-name globs and symlinks, and a `Binary files` section.
  Each sets out what was decided, why, and where it differs from grep.
- End-to-end tests for folder search in `tests/cli/walk.rs`, and for binary
  files in `bytes.rs`. Unit tests for the globs in `walk.rs`, for binary
  input in `search.rs` and for the new flags in `cli.rs`.

#### Changed

- The lines of a binary file are no longer printed. Before, a line that
  matched was printed with the bytes it has, which put the contents of
  programs and object files on the terminal. For a file that is named, or
  standard input, one line on stderr now stands in for them, as in grep:
  `minigrep: target/debug/minigrep: binary file matches`. It is written
  after the lines of the files before it. The exit code is 0, as for any
  match, and the files after it are searched as before.
- A file is binary when it has a NUL byte. One in the first chunk read, which
  for a file is its first 8 KiB, makes the whole file binary. After that the
  file is text up to the first line with a NUL in it: the lines selected
  before that line are printed, and none from it on. A line with a NUL in it
  is never printed.
- Bytes that are not valid UTF-8 do not make a file binary. Text in another
  encoding is found and printed as before.
- A binary file with no selected line prints nothing and is no match. With
  `-v` the message means that the file has a line that does not match.
- `-c`, `-l` and `-q` count, name and test a binary file that is named like
  any other file, with no message.
- Four things in `DESIGN.md` and `FEATURES.md` were settled or turned
  round. A folder is searched with `-r`, as in grep, where the plan was to
  search it whenever it was named. Hidden files are left out unless
  `--hidden` is given, where the plan was to search them and have a flag to
  leave them out. The two questions under `Not decided yet`, symlinks and
  binary files, are answered. And the include and exclude globs moved from
  stage 7 to stage 4.
- `walk.rs` is no longer empty. It is a `Walk`, built once from its options,
  which can fail on a glob. It says what each path on the command line
  stands for, also `-` and no path at all, and of each file whether it was
  named or found under a folder. It uses `walkdir` for the walking and the
  `ignore` crate for the globs.
- `search()` in `search.rs` now says whether it found nothing, a selected
  line, or a selected line in binary input, and takes what to do about
  binary input as an option.
- `--help` lists the new flags, and says of `[FILE]` that folders can be
  given with `-r`.

#### Fixed

- A file that the output was being written to was searched like any other, so
  `minigrep fish a.txt found.txt > found.txt` found its own output in
  `found.txt` and wrote it there again until the disk was full. `-r` makes
  that easy to run into, as in `minigrep -r fish . > found.txt`. Such a file
  is now left out and reported as
  `minigrep: found.txt: input file is also the output`, with exit code 2, as
  in grep. With `-c`, `-l` and `-q` it is still searched. Unix only.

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
