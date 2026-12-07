# Changelog

Changes to minigrep, newest first.

## Unreleased

### `-e=foo`, `-A=1` and slashes at the end of a folder, checked over at the end of the day (2026-12-07)

No change to the code. The work since the check before this one is the
three entries below, each written when its change was done: `-e=foo`
searches for `=foo`, `-A=1` and its kin are wrong usage, and `-r` prints
slashes in a row at the end of a folder as one. This entry is the check
at the end, and what a read through `src/` at the start of the day found.

#### Checked

- The whole test suite passes: 305 unit tests and 267 end-to-end tests.
  It was run three times on four cores and once on one core, and no test
  failed in any run. Nothing had to be fixed. The build gives no warning,
  and the release build is made.
- What the three entries report as done was run by hand once more:
  `-e=fish`, `-ne=`, `-A=1`, `-m=1`, `-rj=2`, and `-r` over `tree//`,
  `.//` and `tree//sub//`. Each did what its ticked item in
  `FEATURES.md` says, with the exit code of `grep`. No other item could
  be ticked.
- 20 of the 23 open items of stages 1 to 5 in `FEATURES.md` were run
  again, and each is still open. The three left out are standard input
  that is also the output, which fills the disk, and the two that need a
  terminal: an empty `NO_COLOR`, and the test of colour on a terminal.
  Of stage 7, the ignore file that cannot be read, the line that is not
  valid UTF-8 and `walkdir` in `Cargo.toml` were looked at again, and
  are as their items say.
- The open items of stage 6 were not timed again, apart from the two new
  ones below.
- Before the three changes, the search of blocks was held against the
  search of lines for about 7,500 patterns made at random, with flag
  groups, `\A`, `(?x)`, classes, several `-e`, `-i`, `-w`, `-x` and
  `-F`: the lines selected were in each case the ones that `-v` leaves
  out, which reads every line. And 1,500 searches made at random with
  context flags, `-m`, `-o`, `-c` and `-v` gave the output and the exit
  code of `grep`, byte for byte. Nothing was found. The scripts were in
  `scratch/`, which git does not keep.

#### Found and left open

New items in stage 6 of `FEATURES.md`. Nothing was changed for them.

- A pattern with a wildcard, a wide class or a repetition in front of
  its text takes 3 to 9 times the time grep takes where no line matches:
  with `-c`, 0.065 s against 0.007 s for `.zzz` on 30 MB of text, and
  0.075 s against 0.023 s for `\w+Exception` on 33 MB of source code.
  `zzz` alone and `[a-z]zzz` take 0.01 s. The item was written earlier
  in the day with figures that were the best of 3. They are now the
  best of 9, timed again for this check on files made the same way,
  which were not kept.
- A `|` anywhere in a pattern with `^` or `$` has every line read for
  it: `water.oil.water$|^zzzz` takes 0.070 s where `water.oil.water$`
  takes 0.021 s. The two as `-e` take 0.068 s, though they are not kept
  out of blocks. It was not looked into.

### `-r` prints slashes in a row at the end of a folder as one (2026-12-07)

An open item of stage 4 of `FEATURES.md`.

#### Fixed

- `minigrep -r fish .//` printed `.//a.txt`, and `tree//` gave
  `tree//sub/a.txt`. The slashes at the end of a folder are now one slash
  in the paths under it, as in grep: `./a.txt` and `tree/sub/a.txt`. It
  is so for lines, with `-c` and `-l`, and in a message about something
  under the folder, as in `minigrep: tree/locked: Permission denied`.
- What grep leaves as it is, is left as it is: slashes in a row anywhere
  else, as in `tree//sub/a.txt` for `tree//sub`, and the name of the
  folder in a message about the folder itself, as in
  `minigrep: locked//: Permission denied`. A path that is not a folder,
  and a folder without `-r`, are named as they were given.
- For 28 ways to give a folder or a file, with and without `-r`, the
  output, the messages and the exit code were those of `grep`: `tree`
  with no, one, two and three slashes, `.//`, `tree//sub//`, `tree/.//`,
  an absolute path, a symlink, a folder that cannot be read, one with
  such a folder in it, a path that is not there, `-l` and `-c`.

#### Changed

- `walk.rs` cuts the slashes off before the folder is walked, by the
  rule grep has: with three bytes or more, all but one of the slashes at
  the end go. So `//` alone stays, and `///` is `/`. Those two were not
  run against grep, which would have searched the whole disk.
- A path that is not valid UTF-8 is cut on Unix only.
- `DESIGN.md` says this under "Searching folders".
- Three unit tests in `walk.rs`, one end-to-end test in
  `tests/cli/walk.rs` and two cases in the one on a folder that cannot
  be read. The suite is 305 unit tests and 267 end-to-end tests, and
  passes.

### `-A=1`, `-B=1`, `-C=1` and `-m=1` are wrong usage (2026-12-07)

An open item of stage 3 of `FEATURES.md`.

#### Fixed

- A `=` right after `-A`, `-B`, `-C` or `-m` was dropped, so `-A=1` was
  `-A 1`. It is now part of the value, as in grep, and `=1` is no
  number: `minigrep -A=1 fish pond.txt` is wrong usage, reported as
  `minigrep: invalid value '=1' for '--after-context <NUM>': not a number of lines; try 'minigrep --help'`
  with exit code 2. It is the same among other short options, as in
  `-nC=1`.
- `-A1`, `-A 1`, `--after-context=1` and `--after-context 1` are one
  line, as they were, and so for the other three flags. The exit codes
  of `-A=1`, `-B=1`, `-C=1`, `-m=1`, `-nC=1`, `-cm=1`, `-A=`, `-A1`,
  `-m1`, `--context=1` and `--max-count=1` were those of `grep`.

#### Changed

- `-j=2` is wrong usage too, where it was two threads. grep has no `-j`.
  The rule is now one for every short option that takes a value: a `=`
  right after it is part of the value. `--threads=2` is as it was.
- In `cli.rs` the `=` is written twice after any short option with a
  value, where the entry below did it for `-e` alone.
- `DESIGN.md` says this under "Several patterns", and where it sets out
  the NUM of the context flags, of `-m` and of `-j`.
- One more unit test in `cli.rs`, and new cases in three end-to-end
  tests, in `context.rs`, `flags.rs` and `walk.rs`. The suite is 302
  unit tests and 266 end-to-end tests, and passes.

### `-e=foo` searches for `=foo` (2026-12-07)

An open item of stage 3 of `FEATURES.md`.

#### Fixed

- A `=` right after `-e` was dropped, so `minigrep -e=foo` searched for
  `foo` and `minigrep -e=` for the empty pattern, which selects every
  line. It is now the first character of the pattern, as in grep, also
  among other short options as in `-ne=foo` and `-2e=foo`, and before a
  pattern that is not valid UTF-8 (on Unix).
- `-e =foo`, `-efoo=bar`, `--regexp=foo` and `--regexp==foo` search for
  what they did: `=foo`, `foo=bar`, `foo` and `=foo`. Each of these and
  of the ones above selected the lines `grep` selects, on one file.

#### Changed

- clap takes one `=` after a short option as a separator. `cli.rs` now
  writes the `=` after `-e` twice before clap sees the arguments, in the
  function that writes out `-NUM`, which is now named `spell_out`.
- `-A=1`, `-B=1`, `-C=1`, `-m=1` and `-j=1` are taken as before. The open
  item on them in `FEATURES.md` no longer points at `-e=foo`.
- `DESIGN.md` says this under "Several patterns".
- Three unit tests in `cli.rs` and one end-to-end test in `flags.rs`.
  The suite is 301 unit tests and 266 end-to-end tests, and passes.

### Ignore rules, `-w` and `-x`, checked over at the end of the day (2026-12-07)

No change to the code. The work since the check of stage 6 is the three
entries below, each written when its change was done: a folder search
leaves out what git ignores, `-w`, and `-x`. This entry is the check at
the end.

#### Checked

- The whole test suite passes: 298 unit tests and 265 end-to-end tests.
  It was run four times on four cores and once on one core, and no test
  failed in any run. Nothing had to be fixed. The build gives no warning,
  and the release build is made.
- What the three entries report as done was run by hand once more: what
  `-r` leaves out and `--no-ignore` takes in, a path that is named, a
  `!.env` line, the warning for a line that cannot be used with exit
  codes 0 and 1, whole words, and whole lines. Each did what its ticked
  item in `FEATURES.md` says. No other item could be ticked.
- 24 of the 26 open items of stages 1 to 5 in `FEATURES.md` were run
  again, and each is still open. The two left out are standard input
  that is also the output, which fills the disk, and the test of colour
  on a terminal. Of stage 7, the ignore file that cannot be read and the
  line that is not valid UTF-8 were run again, and are as their items
  say.
- The open items of stage 6 were not timed again.

#### Changed

- `FEATURES.md`, stage 4: the open item on `--exclude-dir` now says that
  a line in a `.ignore` file leaves a folder out.
- `FEATURES.md`, stage 6: the open item on the walk now says that its
  times are those of `--no-ignore`.

#### Found and left open

New items in `FEATURES.md`. Nothing was changed for them.

- A pattern that starts with `.*` takes twice the time grep takes:
  `.*end` with `-c` on 30 MB took 0.068 s against 0.034 s, and 0.071 s
  against 0.033 s with `-x`. `end$` took 0.015 s against 0.029 s. The
  entry on `-x` had the first in its table only. It was timed again for
  this check, on a file made like the one of that entry, which was not
  kept. It was not looked into. Stage 6.
- Three patterns with `-x` took 0.032 s against 0.026 s in grep, and
  0.024 s against 0.081 s without `-x`. The entry on `-x` had this in its
  table only. Stage 6.
- That a `.gitignore` outside any git repository is not gone by is
  neither tested nor tried by hand. The entry on ignore rules had this
  under "Not done", and `FEATURES.md` did not. Stage 7.
- `walkdir` is still named in `Cargo.toml` and not used. The same entry
  had this under "Not done" too. Stage 7.

### `-x` matches whole lines only (2026-12-07)

Not an item of `FEATURES.md` until now. It is in stage 3, ticked.

#### Added

- `-x` (`--line-regexp`) selects a line only when the pattern matches all
  of it, from its first character to its last. `minigrep -x fish` selects
  the line `fish`, and not `one fish`, `fish ` or `fishing`. The rule and
  both names are grep's.
- The pattern is taken as a whole: `-x 'red|fish'` selects the lines `red`
  and `fish`, and not `redfish`. The empty pattern selects the lines with
  nothing in them.
- It works with `-F`, `-i`, `-v`, `-c`, `-l`, `-q`, `-m`, `-e` and the
  context flags as they are. `-o` prints the line, and colours mark all
  of it. `-w` adds nothing to it, as in grep.
- Against `grep -x`, with `-E` and with `-F`, the lines selected and the
  parts `-o` prints were the same for 39 patterns on a file chosen for
  this and for 600 searches made at random. With `-x`, `-w` and `-o`
  together grep prints one empty line more, which is all that differed.

#### Changed

- With `-x` the pattern goes to the `regex` crate as `^(?:PATTERN)$`. It
  is built by what builds a whole word for `-w`, which now takes what to
  put on either side.
- For the search of blocks a pattern with `-x` is one with `^` and `$`: a
  block is searched for it where it has text of three characters or more
  to look for, and its lines are read where it has none.
- `-x` is no longer an unknown flag. Nothing else that was accepted has
  changed, and `-e -x` still searches for `-x`.
- With `-c` on a file of 30 MB, in seconds, best of 15:

  | Pattern | Without `-x` | `-x` | grep 3.11 `-x` |
  |---|---|---|---|
  | `zzzz` | 0.009 | 0.010 | 0.024 |
  | `matcher` | 0.010 | 0.011 | 0.025 |
  | `the end` | 0.012 | 0.015 | 0.026 |
  | `the .*` | 0.043 | 0.036 | 0.060 |
  | `.*end` | 0.069 | 0.070 | 0.034 |
  | `[a-z ]+` | 0.039 | 0.086 | 1.436 |
  | Three patterns | 0.026 | 0.034 | 0.026 |

  Each took the same with `^(...)$` written by hand. Searches without
  `-x` are built as they were.
- `DESIGN.md` has the rule, how it is built and the reasons under "Whole
  lines with `-x`".
- `README.md` and `--help` have the flag.
- Unit tests in `matcher.rs`: tables of what is a whole line, with the
  other flags, with `-w`, several patterns, the parts of a line, a
  pattern that ends in a comment, an invalid pattern, and blocks. Four
  patterns as whole lines in the test in `search.rs` that runs each
  search with blocks and without. One test in `cli.rs`. Six end-to-end
  tests in `flags.rs` and one in `color.rs`.
- The suite is 298 unit tests and 265 end-to-end tests. It was run three
  times on four cores and once on one core, and no test failed.

### `-w` matches whole words only (2026-12-07)

The open item of stage 3 of `FEATURES.md`.

#### Added

- `-w` (`--word-regexp`) makes a match count only where it is a whole
  word: where no letter, digit or underscore comes right before it, and
  none right after it. `minigrep -w fish` finds `one fish` and `(fish)`,
  and not `catfish`, `fishing` or `fish_tank`. The rule and both names
  are grep's.
- The rule looks at what is on either side of the match, whatever the
  pattern is. `-w @home` matches in `at @home` and not in `me@home`. A
  line matches if any match on it is a whole word, so `-w foo` matches
  `foobar foo`.
- A word character is a letter, a digit or an underscore of any script,
  as `\w` is: `-w caf` does not match `café`. A byte that is not valid
  UTF-8 is none.
- It works with `-F`, `-i`, `-v`, `-c`, `-l`, `-q`, `-m`, `-e` and the
  context flags as they are. `-o` prints the whole words, and colours
  mark them.
- The lines selected are those of `grep -E -w`: for 50 patterns on a file
  chosen for this, and for 2,196 of 2,200 searches made at random. The
  other four are a case where grep passes by an empty match.

#### Changed

- With `-w` the pattern goes to the `regex` crate between
  `(?:\b{start-half}|\b{start})` and `(?:\b{end-half}|\b{end})`, in a
  group. It is the one place where a pattern is not handed on as it was
  typed. Everything else sees a regex as before: the search of blocks,
  `-o`, colours and several patterns have no code for `-w`.
- A block ends before the first line with a byte outside ASCII with
  `-w`, as it does for a pattern with `\b`.
- With `-c` on a file of 30 MB, in seconds, best of 15:

  | Pattern | Without `-w` | `-w` | grep 3.11 `-w` |
  |---|---|---|---|
  | `zzzz` | 0.010 | 0.011 | 0.008 |
  | `matcher` | 0.011 | 0.011 | 0.029 |
  | `the` | 0.043 | 0.059 | 0.235 |
  | `were\|been` | 0.042 | 0.051 | 0.125 |
  | `[a-z]+ing` | 0.084 | 0.091 | 0.183 |
  | Four patterns | 0.051 | 0.080 | 0.141 |

  `\bthe\b` took 0.061 s. Searches without `-w` are built as they were.
- `DESIGN.md` has the rule, how it is built, where it differs from grep
  and the reasons under "Whole words with `-w`".
- `README.md` and `--help` have the flag.
- Unit tests in `matcher.rs`: tables of what is a whole word, with the
  other flags, several patterns, the parts of a line, a pattern that ends
  in a comment, an invalid pattern, and blocks. Six patterns as whole
  words in the test in `search.rs` that runs each search with blocks and
  without. One test in `cli.rs`. Six end-to-end tests in `flags.rs` and
  one in `color.rs`.
- The suite is 289 unit tests and 258 end-to-end tests. It was run three
  times on four cores and once on one core, and no test failed.
- `FEATURES.md` has the item ticked.

#### Found and left open

New items in stage 3 of `FEATURES.md`.

- Next to a byte that is not valid UTF-8, a match that itself starts or
  ends with something that is not a word character is not a whole word
  here, and is one in grep: `-w @home` does not match `\xff@home`. The
  `regex` crate has nothing that says "no word character before" and
  holds after such a byte. `-w home` does match `\xffhome`.

Not items, since grep is the one that is off: of the parts `-o` prints
with `-w`, grep misses some that minigrep prints, in 2 to 5 of 400
patterns made at random. `DESIGN.md` has an example.

### A folder search leaves out what git ignores, and `--no-ignore` takes it in (2026-12-07)

The first two items of stage 7 of `FEATURES.md`. A search with `-r` went
through everything that is not hidden, build output in `target` included.

#### Added

- `--no-ignore` makes `-r` search the files and folders that git ignores
  too. With it no ignore file is read.

#### Changed

- A search with `-r` leaves out the files and folders that git ignores.
  Before, every file that is not hidden was searched. The plan in
  `DESIGN.md` and `FEATURES.md` was a flag to ask for this, and it was
  built that way first, as `--gitignore`. It was turned round on the same
  day, and there is no `--gitignore`.
- The rules are read where git reads them: `.gitignore` files in the
  folder that is searched, under it and above it up to the top of the
  repository, `.git/info/exclude`, and the file for all the repositories
  of a user, which `core.excludesFile` names or which is
  `~/.config/git/ignore`. `.ignore` files are read too, and their lines
  win over git's.
- git's rules count only inside a git repository, and a `.gitignore`
  above the top of one says nothing of the files in it.
- An ignored folder is not read. Nothing is printed for what is left out,
  in any mode.
- A file or folder named on the command line is searched whatever the
  rules say, and so is the working directory when no path is given:
  `minigrep -r fish target` searches `target`.
- A hidden file stays left out unless `--hidden` is given, also when a
  line such as `!.env` names it. `--include` and `--exclude` pick among
  the files the rules have left. Without `-r` nothing has changed.
- A line of an ignore file that cannot be used gets a warning on stderr,
  and the search goes on:
  `minigrep: tree/.gitignore: line 2: error parsing glob '[z-a]': invalid range; 'z' > 'a'`.
  The exit code is not changed by it. It was 2 at first, which every
  folder search in a repository with such a line would then have ended
  with.
- The folders are walked by the `ignore` crate, where `walkdir` walked
  them. `walk.rs` turns every filter of `ignore` off, and then the five
  that are ignore rules on, unless `--no-ignore` is given. The test for
  hidden names is still minigrep's own.
- With `--no-ignore`, what is printed is what it was before. The message
  for a folder that cannot be read is still the operating system's:
  `ignore` wraps it, and `walk.rs` takes it back out.
- The warning is printed with the control characters of the line
  escaped, as the name of a file is in a message.
- `walk.rs` hands out a warning in the stream of inputs, next to a
  folder that cannot be read, and `main.rs` writes it in its place
  without making the exit code 2.
- A folder search where the rules leave nothing out is slower than it
  was. On a tree of 6,000 files in 320 folders, on four cores, in seconds,
  best of 40. "Before" is the walk on `walkdir`:

  | Search | Before | `--no-ignore` | With the rules |
  |---|---|---|---|
  | The walk alone, no file searched | 0.011 | 0.011 | 0.018 |
  | No line matches, `-j 1` | 0.034 | 0.034 | 0.043 |
  | No line matches, four threads | 0.014 | 0.014 | 0.023 |

  Where they leave much out it is faster: a search of this repository,
  with `target` and `scratch` left out, took 0.003 s, and 0.022 s with
  `--no-ignore`.
- `DESIGN.md` has the rules, the reasons and what follows from them under
  "Ignore rules", and what the swap took under "walkdir first, ignore
  later". "Skipping git-ignored files by default" is gone from "What
  minigrep won't do". The other places that spoke of the swap as still to
  come, or of git-ignored files as searched, now say what was done.
- `README.md` and `--help` have the flag, and say of `-r` what it leaves
  out.
- Unit tests in `walk.rs` for what an error of the walker is reported as,
  and one in `cli.rs` for the flag. In `tests/cli/walk.rs`, ten new
  end-to-end tests, and the test that git-ignored files are searched is
  now the test of `--no-ignore`. The other folder tests are as they were.
- Every temp dir of the end-to-end tests now has an empty `.git` folder,
  and every command a home folder of its own, in `tests/cli/util.rs`.
  Without them the `.gitignore` of this repository and the settings of
  whoever runs the tests would say what a test searches.
- The suite is 279 unit tests and 251 end-to-end tests. It was run three
  times on four cores and once on one core, and no test failed.
- `FEATURES.md` has the two items ticked, with the rules that came with
  them, and new ones for what is left.

#### Not done

- `walkdir` is still named in `Cargo.toml`. Nothing in `src/` uses it
  now. `Cargo.toml` and `Cargo.lock` were left as they are.
- That a `.gitignore` outside any git repository is not gone by was not
  tried. Every folder that can be written to here is inside the
  repository of minigrep. `DESIGN.md` has this under "Not covered by
  tests".

#### Found and left open

New items in `FEATURES.md`. Nothing was changed for them.

- The walk takes 1.6 times as long with the rules as with `--no-ignore`.
  Stage 7.
- An ignore file that cannot be read is taken as empty, and a line of one
  that is not valid UTF-8 ends the reading of the file. `ignore` says
  nothing of either, so more is searched than the rules ask for, without
  a word. Stage 7.
- With `-r` and no path, a folder that cannot be read is named with a
  `./` in front, as in `minigrep: ./locked: Permission denied`, where its
  files are named without and grep says `locked`. This was so before
  today. The message about a line of an ignore file has the same `./`.
  Stage 4.

### Stage 6 so far, checked over at the end of the day (2026-12-07)

No change to the code. The day's work is the five "Speed" entries below,
each written when its change was done: lines passed over in blocks, a
folder searched on several threads, `-j`, several patterns in one pass,
and patterns with `^` or `$`. This entry is the check at the end.

#### Checked

- The whole test suite passes: 273 unit tests and 241 end-to-end tests.
  It was run five times on four cores and once on one core, and no test
  failed in any run. Nothing had to be fixed. The build gives no warning.
- 23 of the 25 open items of stages 1 to 5 in `FEATURES.md` were run
  again, and each is still open. The two left out are
  standard input that is also the output, which fills the disk, and the
  test of colour on a terminal.
- The items of stage 6 that are ticked are the ones the five entries
  below report as done. No other item could be ticked.

#### Changed

- `FEATURES.md`, stage 2: the item that `-q` does not open the inputs
  after the first match now says that the files under a folder are the
  exception.
- `FEATURES.md`, stage 3: the open item on `-F` with `-i` now names `k`
  and `s` next to the letters outside ASCII. 60,000 times either is
  turned down as too big, and 60,000 times `a` is not.
- `FEATURES.md`, stage 6: the open item on a repeatable timing run now
  covers the one file as well as the tree, and says how timings are run
  today.
- `DESIGN.md`, "The number of threads": what `-j 8` took against `-j 4`.

#### Found and left open

New items in stage 6 of `FEATURES.md`. Nothing was changed for them.

- With `-i`, two patterns take 1.5 times as long as one where many lines
  match. The entry on several patterns had this and `FEATURES.md` did not.
- With `-r` and `-q`, files after the first selected line are opened by
  the other threads: 49 of 60 small files that all match, counted with
  `strace` on four cores. With `-j 1`, and for files that are named, it is
  the one file. The entry on threads had this under "Changed" only.
- `-j 8` on four cores took 1.5 times as long as `-j 4` where no line
  matches in the table of the entry on `-j`, and 1.3 times when it was
  timed again for this check. Where many lines match the two took about
  the same. It was not looked into.
- A pattern that is one short piece thousands of times over is slow to
  find in a line that holds it: 20,000 times `a` takes 2.5 s where grep
  takes 0.6 s, with `-F` or without, and with `-v` too, so it is not the
  blocks. 5,000, 10,000 and 20,000 times `é` with `-i` took 0.46 s, 1.4 s
  and 5.1 s. Ordinary text of 60,000 characters as the pattern takes
  0.09 s, where grep takes 2.2 s with `-i`. This came up while the item
  on `-F` was run again. Whether it was so before today was not measured.

### Speed: a pattern with `^` or `$` is no slower in blocks than line by line (2026-12-07)

An item of stage 6 of `FEATURES.md`, found in the timings of several
patterns. `^[a-z]+ the` took 0.31 s on a file of 30 MB where reading every
line takes 0.05 s: passing over lines in blocks made it six times slower.

#### Changed

- The lines before a match in a block are no longer asked about with
  `is_match`. For a pattern of this kind the regex crate took 10 to 18
  times as long to say that lines hold no match that way as with `find`
  or `shortest_match`. That was most of the 0.31 s.
- For a pattern that cannot match a newline, a block is searched once with
  `find`, where it was searched twice. This holds for every such pattern,
  with an anchor or not, and for plain text with `-F`.
- For a pattern with `^` or `$` that is more than its text, the first
  1,024 bytes of a block are looked through for that text. Where it is
  there more than once for every eight lines, the block is not searched
  and its lines are read: 16 of them, and twice as many after each such
  block in a row.
- What is selected and printed is the same.
- With `-c` on a file of 30 MB with lines of 70 bytes, in seconds. "Lines"
  is the same search with blocks turned off, by a switch that was in the
  source for these timings only:

  | Pattern | Before | After | Lines | grep 3.11 |
  |---|---|---|---|---|
  | `^[a-z]+ the` | 0.324 | 0.049 | 0.053 | 0.78 |
  | `[a-z]+ the$` | 0.711 | 0.038 | 0.039 | 0.21 |
  | `^[a-z]+ th.*ing$` | 0.109 | 0.052 | 0.053 | 0.12 |
  | `^.*the$` | 0.123 | 0.096 | 0.093 | 0.11 |
  | `^the` | 0.046 | 0.035 | 0.043 | 0.048 |
  | `^[a-z]+ matcher` | 0.023 | 0.016 | 0.050 | 0.097 |
  | `^SIGPIPE` | 0.013 | 0.011 | 0.043 | 0.011 |

- Of 36 patterns with `^` or `$` that were timed against their lines, none
  took more than 1.07 times as long, which is what two runs differ by. On
  lines of 320 bytes the most was 1.08 times.
- Searches without `^` or `$` take what they took, within what two runs
  differ by.
- `DESIGN.md` has the rules and the reasons under "Passing over lines in
  blocks", in "Patterns with `^` or `$`".
- Unit tests in `matcher.rs`: the text of a pattern, how frequent it has
  to be, which patterns can match a newline. In `search.rs`: the wait
  after a block that is not searched, and five such patterns in the test
  that runs each search with blocks and without. An end-to-end test in
  `basic.rs` on a file where the text is frequent in one half and rare in
  the other.
- `FEATURES.md` has the item ticked, and new ones for what is left.

#### Found and left open

New items in stage 6 of `FEATURES.md`.

- With the text on one line in four to eight, blocks would be faster for
  `^[a-z]+ text` and the lines are read.
- `^of` has too little text to count and is read line by line. A block
  took half the time.
- Which text the regex crate looks for in a block was measured for the
  shapes that were timed, and is not known. A pattern of another shape
  can still take longer in blocks than its lines.
- `^[0-9]+`, which is read line by line for having no text, took half the
  time in blocks with the one search there is now. `^$` took 2.6 times as
  long, so the rule stays.

### Speed: several patterns are searched for in one pass (2026-12-06)

An item of stage 6 of `FEATURES.md`. With `-e a -e b`, or patterns on
several lines of one argument, a line that was read was searched once for
each pattern until one matched. Sixteen patterns took three to eight
times as long as one wherever many lines were read.

#### Changed

- Whether a line matches takes one search of the line for any number of
  patterns. They are joined into one regex, `(?:a)|(?:b)`, which is asked
  in place of each pattern in turn.
- For `-o` and for colours, with eight patterns or more, a
  `regex::bytes::RegexSet` first tells which patterns match the line, and
  only those are searched for its parts. With fewer patterns that would
  cost more than it saves.
- What is selected and what is printed is the same as before, also which
  part comes first where two patterns match at one place.
- Patterns that cannot be joined, such as two that name a group the same,
  are asked about through the set. Patterns that are too big for both are
  searched for one by one as before.
- On a file of 30 MB with lines of 70 bytes, in seconds, by the number of
  patterns. All but the last are on no line, and the last is on four lines
  in ten:

  | Search | 1 | 2 | 4 | 8 | 16 | 256 | 16 before |
  |---|---|---|---|---|---|---|---|
  | `-c`, plain words | 0.043 | 0.045 | 0.049 | 0.048 | 0.056 | 0.060 | 0.228 |
  | `-c`, regexes | 0.055 | 0.062 | 0.059 | 0.062 | 0.062 | 0.069 | 0.323 |
  | `-c -i`, plain words | 0.051 | 0.076 | 0.085 | 0.065 | 0.077 | 0.112 | 0.398 |
  | `-c -v`, no pattern on a line | 0.036 | 0.043 | 0.047 | 0.047 | 0.044 | 0.056 | 0.211 |
  | The lines printed | 0.084 | 0.083 | 0.079 | 0.080 | 0.089 | 0.100 | 0.244 |
  | `-o` | 0.089 | 0.107 | 0.123 | 0.149 | 0.160 | 0.244 | 0.345 |
  | `--color=always` | 0.117 | 0.154 | 0.160 | 0.209 | 0.212 | 0.301 | 0.438 |

- A search where no pattern, or only a rare one, is on a line is as fast as
  it was for any number of patterns: 0.012 to 0.020 s.
- `DESIGN.md` has the rules and the reasons under "Several patterns".
- Unit tests in `matcher.rs`: which lists of patterns are joined and which
  have a set, and for 21 lists that every way gives the same lines and the
  same parts as the patterns one by one. An end-to-end test in `flags.rs`
  with ten patterns and each of the other flags.
- `FEATURES.md` has the item ticked, and new ones for what is left.

#### Found and left open

New items in stage 6 of `FEATURES.md`.

- The parts of a line still cost more with more patterns, up to eight:
  `-o` takes 1.2 times as long with two patterns as with one, and 1.8
  times with 16. A pattern that is on the line is searched for on its own.
- With `-i`, two patterns take 1.5 times as long as one where many lines
  match. More patterns take no longer than two.
- One pattern with `^` and text that is on many lines, such as
  `^[a-z]+ the`, takes six times as long in blocks as line by line: 0.31 s
  against 0.05 s. This was so before, and showed up in these timings.

### Speed: `-j` sets the number of threads (2026-12-06)

An item of stage 6 of `FEATURES.md`. The number of threads of a folder
search followed the cores, and `taskset` was the only way to change it.

#### Changed

- `-j NUM` (`--threads NUM`) sets how many threads a search with `-r` has
  in all, with the first one counted. `-j 1` searches the files in turn on
  one thread and starts no other. Without the flag the number is that of
  the cores, as before.
- A NUM of 0 leaves the number to the machine, and the last `-j` counts,
  so `-j 0` takes back one given earlier. A NUM above 256 stands for 256.
  A NUM that is not a whole number of 0 or more is wrong usage.
- The output, the messages on stderr and the exit code are the same for
  every NUM. Without `-r`, and for files that are named, the flag changes
  nothing.
- On four cores, for the tree of 6,000 files given five times over, in
  seconds. `-j 4` is the default there, and `-j 1` takes what
  `taskset -c 0` took:

  | Search | `-j 1` | `-j 2` | `-j 3` | `-j 4` | `-j 8` |
  |---|---|---|---|---|---|
  | No line matches | 0.179 | 0.145 | 0.077 | 0.060 | 0.093 |
  | 375 lines match | 0.177 | 0.168 | 0.077 | 0.069 | 0.096 |
  | 46,665 lines match | 0.212 | 0.205 | 0.107 | 0.102 | 0.099 |
  | 607,380 lines match | 0.459 | 0.397 | 0.242 | 0.209 | 0.212 |

- `DESIGN.md` has the rules under "Searching on several threads", in "The
  number of threads".
- Unit tests in `cli.rs`. End-to-end tests in `walk.rs`: the output on a
  tree of 400 files for eight numbers of threads, and on Linux the number
  of threads the run has, counted in `/proc`.
- `FEATURES.md` has the item ticked.

#### Found and left open

A new item in stage 6 of `FEATURES.md`.

- `-j 2` gains little over `-j 1`: 0.8 to 1.0 times the time. The first
  thread mostly waits while the one other thread searches.

### Speed: a folder is searched on several threads (2026-12-06)

An item of stage 6 of `FEATURES.md`. `-r` was timed against `grep -r`
first, on a tree of 6,000 text files: minigrep took 1.1 to 1.2 times as
long when no line or few lines matched and the same time otherwise, on one
thread like grep.

#### Changed

- With `-r`, the files found under a folder are searched on several
  threads: one for each core but one, next to the thread that walks the
  folders and writes the output. The output is what it was, byte for byte
  and in file-name order, and so are the messages on stderr, their place
  among the lines, and the exit code. On four cores, for that tree given
  five times over, in seconds:

  | Search | One thread | Threads | grep -r |
  |---|---|---|---|
  | No line matches | 0.190 | 0.078 | 0.146 |
  | 375 lines match | 0.178 | 0.076 | 0.139 |
  | 46,665 lines match | 0.222 | 0.110 | 0.227 |
  | 607,380 lines match | 0.441 | 0.216 | 0.426 |

- The output of a file is held in memory until the files before it have
  been written, up to 1 MiB of it. A file that prints more is searched
  again in its turn and written as it is found, as before.
- A file that is named on the command line, and standard input, are
  searched as before, also with `-r`. Without `-r` nothing changes.
- With one core, or when the system lets no thread be started, the files
  are searched in turn as before.
- With `-q`, files after the first selected line can have been read by
  another thread. Nothing is printed or reported of them.
- The new `threads.rs` hands items to threads and gives back what came of
  them in order. `printer.rs` can print the lines of a file into memory and
  write them out later. `main.rs` puts the two together.
- `DESIGN.md` has a section "Searching on several threads", seven modules
  in "Layout", and the walk in place of the search under "Not decided yet".
- Unit tests in the new `threads.rs` and in `printer.rs`. End-to-end tests
  in `walk.rs` on a tree of 400 files, and one for a closed pipe in
  `basic.rs`.
- `FEATURES.md` has the item ticked, and new ones for what is left.

#### Found and left open

New items in stage 6 of `FEATURES.md`.

- The walk of the folders is on one thread and is now most of the time: a
  third of a search on one thread. On four cores a folder search is 2.4
  times as fast, not 4.
- There is no flag for the number of threads.
- Files that are named are not searched on several threads.

### Speed: lines that do not match are passed over in blocks (2026-12-06)

The start of stage 6 of `FEATURES.md`. A plain search of one large file was
timed against grep 3.11 first. minigrep took 2.5 to 4 times as long when no
line or few lines matched, and 19 times as long when the lines were short.
The cost was per line, about 55 ns for each line read.

#### Changed

- Where few lines match, the lines that do not are passed over a block at
  a time, without being read one by one. The output and the exit code are
  what they were. On a file of 30 MB, in seconds:

  | Search | Lines | Before | After | grep |
  |---|---|---|---|---|
  | No line matches | about 8 bytes | 0.219 | 0.012 | 0.013 |
  | About 100 lines match | about 8 bytes | 0.214 | 0.011 | 0.012 |
  | 0.3% of the lines match | about 8 bytes | 0.212 | 0.019 | 0.033 |
  | 7% of the lines match | about 8 bytes | 0.254 | 0.088 | 0.082 |
  | No line matches | about 70 bytes | 0.047 | 0.012 | 0.013 |
  | About 100 lines match | about 70 bytes | 0.046 | 0.014 | 0.012 |
  | 2% of the lines match | about 70 bytes | 0.051 | 0.020 | 0.034 |

- It holds for `-n`, `-c`, `-l`, `-q`, `-o`, `-i`, `-F`, `-A`, `-B`, `-C`,
  `-m` and several patterns, for files and for standard input.
- Where many lines match, and with `-v`, every line is read as before and
  the time is what it was, within what two runs differ by.
- Some patterns are still searched for line by line: one with `\A` or
  `\z`, one with `^` or `$` that sets the flag `m` or `R` itself, and one
  with `^` or `$` and no text to look for, such as `^$` and `^[0-9]+`. The
  last is left out because a block took longer for it than its lines.
- `matcher.rs` builds one more regex, of all the patterns joined, and says
  how many lines at the start of a block do not match. `search.rs` passes
  over those lines, counts them for the line numbers, looks through them
  for a NUL, and keeps the lines that `-B` may have to print. It tries
  blocks less and less often where they pass over too little.
- `DESIGN.md` has a section "Passing over lines in blocks" with how it is
  done, what was measured and what was turned down.
- Unit tests in `matcher.rs` and `search.rs`, among them one table of
  patterns where no line that matches may be passed over and one that runs
  each search with blocks and without. An end-to-end test in `basic.rs`
  searches a file of 200,000 lines.
- `FEATURES.md` has the items of stage 6 that are done ticked, and new
  ones for what is left.

#### Found and left open

New items in stage 6 of `FEATURES.md`.

- A pattern with `^` or `$` and no text to look for gains nothing. On short
  lines `^$` takes twice the time grep takes.
- A regex with `\b` gains less in text that is not ASCII: a block ends
  before the first line with a byte outside ASCII.
- Reading a line costs what it did. When every line matches, short lines
  take 1.3 times the time grep takes, and `-v` 1.6 times.
- The timing was run by hand on one file. The repeatable run on a folder
  tree is still open.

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
