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

- A folder given as a path is searched recursively when `-r` is given.
  Without `-r` it is a file that cannot be read, reported as
  `Is a directory`. The details are in "Searching folders" below.
- Folder search leaves out hidden files and folders, the ones whose name
  starts with a dot, unless `--hidden` is given. Every other file is
  searched, also a git-ignored one. Ignore rules are a later, opt-in extra.
- Folder search can be narrowed by file name: `--include GLOB` searches only
  the files whose name matches, and `--exclude GLOB` leaves out the ones
  whose name does. A file named on the command line is searched whatever the
  globs say.
- Files are visited in file-name order within each directory, so the output is
  the same on every run and every filesystem. Paths given on the command line
  are searched in the order given.
- Exit codes follow grep: 0 when something matched, 1 when nothing matched,
  2 on an error. If one file fails, the others are still searched and the exit
  code is 2. The one exception is `-q`, below.
- Results go to stdout and errors to stderr, with the path in the message.
  The message about a file that failed is written after the lines of the
  files before it, so the two streams read in order on a terminal.
- A file with a NUL byte in it is binary, and its lines are not printed. If
  one of them is selected, stderr gets `minigrep: PATH: binary file matches`
  in their place, and the exit code is 0. A binary file that was not named
  but found under a folder is passed over without that message, unless
  `--binary` is given. The details are in "Binary files" below.
- A file that cannot be read gets one message, `minigrep: PATH: REASON`, and
  nothing on stdout, in every mode. So does a folder that cannot be read
  during a folder search. The reason is the operating system's wording. An
  empty path is treated like any other and is reported as a file
  that does not exist; clap's parser for paths would turn it down as wrong
  usage before anything was searched, so the paths are parsed as plain OS
  strings.
- Each line is prefixed with its file name when more than one path is given.
  As in grep, this goes by how many paths were named, not by how many could be
  read. A folder searched with `-r` counts as more than one path, however
  many files it holds. The name is printed the way it was given, byte for
  byte.
- A file that the output is being written to is not searched when lines are
  printed. It is reported as `input file is also the output`, like a file
  that cannot be read, and the exit code is 2, as in grep. Searched, it would
  hand the lines just written to it back to the search, which would write
  them again until the disk is full: `minigrep -r foo . > found.txt` does
  that as soon as a line holding `foo` has reached `found.txt`. With `-c`,
  `-l` and `-q` the file is searched, since what they write cannot grow that
  way. The file is recognised by its device and inode number, so this holds
  on Unix only, and for files but not for standard input.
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
- Only the selected lines are printed, unless `-A`, `-B` or `-C` asks for
  the lines around them too. The details are in "Context lines" below.
- A line is printed whole, unless `-o` asks for only the parts of it that
  match. The details are in "Only the matching parts" below.
- An input is searched to its end, unless `-m` sets a limit on its selected
  lines, or `-l` or `-q` needs only the first. The details are in "A limit
  on the selected lines" below.
- The output is coloured when it goes to a terminal, and not when it goes
  to a pipe or a file. `--color` changes that. The details are in "Colour"
  below.

## Searching folders

`-r` (`--recursive`) makes a folder given as a path stand for the files
under it, to any depth. Flag and behaviour are those of `grep -r`, apart from
the order and from hidden files and binary files, which are left out.

- Without `-r` nothing changes: a folder is reported as `Is a directory` and
  the exit code is 2.
- With `-r` and no path, the working directory is searched and standard input
  is not read. The paths are then printed without `./` in front, as in
  `sub/a.txt`. Standard input can still be named, as `-`.
- With `-r`, a path that is not a folder is searched as it is without `-r`.
- Under a folder only regular files are searched. A FIFO, socket or device
  found there is passed over without a message, since reading one can block
  for ever. Named on the command line it is opened like any other path.
- Under a folder a binary file is passed over without a message, unless
  `--binary` is given. See "Binary files".
- A path under a folder is printed as the folder was given, with the way
  down to the file added: `tree/sub/a.txt` for `tree`, `./tree/sub/a.txt`
  for `./tree`.
- A folder that cannot be read is reported like a file that cannot be read.
  The rest of the tree is still searched and the exit code is 2. A folder
  with no files in it, or none that match, is no error and prints nothing,
  also with `-c`.
- With `-q` the walk ends at the first selected line. The folders after it
  are not read.

The first plan was for a folder to be searched whenever it was named, with no
flag. That gave way to `-r`.

Reasons:

- It is what grep does, and flag names and behaviour follow grep where grep
  has them.
- `minigrep foo *` in a folder that has subfolders stays a search of the
  files in it. Without the flag it would turn into a search of everything
  below, with nothing on the command line to say so.
- A folder named by mistake is reported, not searched.

### Order

Within a folder the entries are taken in the order of their names, compared
as bytes. A subfolder is searched to the bottom at the place its own name
has among them.

```
tree/10.txt
tree/9.txt
tree/Beta.txt
tree/a.txt
tree/b/z.txt
tree/b-side.txt
tree/b.txt
```

- Capitals come before small letters and `10` before `9`. The locale plays
  no part, so the order is the same for everyone.
- `tree/b/z.txt` comes before `tree/b.txt` because `b` sorts before `b.txt`.
  This is not the order `sort` would put the whole paths in.
- A folder is read whole and sorted before its first file is searched.
  Memory use goes with the number of entries in one folder, not in the tree.

grep takes the entries in the order the file system hands them out, which
differs between file systems.

### Hidden files

A file or folder found under a folder is hidden when its name starts with a
dot, as `.git`, `.env` and `.cache` do. A folder search leaves it out, and
does not read a hidden folder at all. `--hidden` makes the search take them
in like any other.

- A path named on the command line is searched whatever its name is:
  `minigrep -r foo .git` searches `.git`, and `minigrep -r foo .env` the
  file. So is the working directory when no path is given, also when it is a
  hidden folder.
- Under a path that was named the rule holds again. `minigrep -r foo .git`
  leaves out `.git/.cache`, and takes it in with `--hidden`.
- Only the name of the entry itself counts. `not.hidden.txt` is not hidden,
  and neither is `tree/.config/a.txt` once `tree/.config` is what was named.
- Without `-r` no folder is searched, and `--hidden` changes nothing.
- Nothing is printed for what is left out. A hidden folder that cannot be
  read gets no message, since it is not read.

The first plan was to search hidden files like `grep -r` does, and to have a
flag to leave them out. It was turned round once folder search was in use.

Reasons:

- What is hidden under a source tree is mostly not what is looked for: `.git`
  holds every version of every file, packed, and a search of it is slow and
  finds binary files.
- It is what ripgrep does, and `--hidden` is ripgrep's name for the flag.
  grep has no flag for it.
- Naming a path is asking for it. Having to add a flag to search `.github`
  when it is on the command line would be a rule nobody expects.

Consequences:

- A match in a hidden file is missed with no word about it, unless
  `--hidden` is given. This is the one place where minigrep leaves out a
  regular file that `grep -r` would search.
- `minigrep -r foo *` searches less than `minigrep -r foo`, and
  `minigrep -r foo .*` more: the shell decides which names are on the
  command line, and those are searched.
- Git-ignored files are still searched. Build output in a folder such as
  `target` is not hidden, and is searched.
- The test is on the name only, on every system. The hidden attribute of
  Windows plays no part.
- `ignore`'s walker has the same filter with the same rule for a path it is
  started on, so the walker swap keeps this.

### File-name globs

`--include GLOB` and `--exclude GLOB` narrow a folder search by the names of
the files. Both can be given several times, and together.

```
minigrep -r fish --include '*.rs' .
minigrep -r fish --exclude '*.lock' --exclude '*.md' .
minigrep -r fish --include '*.rs' --exclude 'test_*' .
```

A file found under a folder is searched when both of these hold:

- There is no `--include`, or its name matches at least one of them.
- Its name matches no `--exclude`.

So a file that both sides match is left out, and the order the flags come in
makes no difference.

- A glob is tried on the name of the file alone, never on its path, and it
  has to match the whole name: `*.rs` matches `main.rs` and not
  `main.rs.bak`.
- A glob is tried on files only. A folder is gone into whatever its name is,
  and `--exclude target` does not leave the folder `target` out.
- A file named on the command line is searched whatever the globs say:
  `minigrep -r fish --include '*.rs' src Cargo.lock` searches `Cargo.lock`.
  So is standard input.
- Without `-r` no folder is searched, and the globs change nothing.
- A file that the globs leave out is not searched in any mode. It gets no
  count with `-c`, and is no match.
- The globs come on top of the other two filters. A hidden file is left out
  unless `--hidden` is given, and a binary file unless `--binary` is, also
  when a glob to include matches its name.

The syntax is that of the `ignore` crate's globs:

| In a glob | Matches |
|---|---|
| `*` | Any run of characters, also none, also a dot at the start. |
| `?` | Any one byte. |
| `[abc]`, `[a-z]` | One character of the class. |
| `[!abc]`, `[^abc]` | One character that is not in the class. |
| `{rs,toml}` | Any one of the alternatives. |
| `\*`, `[*]` | The character itself. |

- Capitals and small letters are told apart, also with `-i`, which is about
  the pattern.
- `?` is one byte, so a character outside ASCII takes two or more of them:
  `caf??.txt` matches `café.txt`, and `caf?.txt` does not.
- A glob that cannot be used ends the run before any input is read, with
  exit code 2, like an invalid pattern, and with `-r` or without:
  `minigrep: invalid glob '[ab' for --include: unclosed character class; missing ']'`.
  The reason is the `ignore` crate's wording.
- A glob with a `/` in it and an empty glob are turned down in the same way.
  Neither can match the name of a file, so `--include 'src/*.rs'` would
  search nothing and say nothing.
- A glob has to be valid UTF-8. One that is not is wrong usage.

The flag names and the rule that a glob is tried on the base name are
grep's. These are not:

- grep tries the globs on the files named on the command line too, and
  without `-r`.
- grep lets the last flag that matches a name win, so the order matters
  there.
- grep's globs have no braces, take `?` as one character, and take a glob
  with a mistake in it as plain text.

Reasons:

- Naming a file is asking for it. This is the rule for hidden files and
  binary files, and one rule for all three is easier to keep in mind than
  grep's.
- "Included and not excluded" can be said in one line. With grep's rule,
  what `--exclude '*.lock' --include 'Cargo.*'` does depends on the order.
- The name alone is what the two uses in view need, "only `*.rs`" and
  "everything but `*.lock`", and it leaves no doubt about what a path is
  relative to.
- The `ignore` crate is used as planned. Its matcher for the globs of a file
  type takes a bare glob and tries it on the name of a file. Its other
  matchers take lines of `.gitignore`, where `!`, `#` and `/` have meanings
  of their own.

Consequences:

- A folder cannot be left out by name. Leaving out `target` takes grep's
  `--exclude-dir`, which is an open item in `FEATURES.md`.
- A glob cannot pick files by the folder they are in. The folder is named
  as the path to search.
- The globs are quoted on the command line, as in `--include '*.rs'`.
  Unquoted, the shell puts the names of matching files in their place.
- `walk.rs` holds the globs, built once before the search starts, in a
  `Walk` that the inputs are asked of.
- When the walker moves to `ignore`, the globs stay a test on the name of
  each file it hands out.

### Symlinks

A symlink named on the command line is followed, to a file or to a folder. A
symlink found under a folder is not followed: what it points at is not
searched, whether that is a file or a folder, and nothing is printed for it.
This is `grep -r`, and what ripgrep does by default.

Reasons:

- A tree is searched in finite time. Links can form a loop, as a link to a
  parent folder does, and the search needs no code to notice one.
- No file is searched twice. A link to a file in the same tree would print
  its lines under two names.
- The search stays inside the folders that were named. A link can point
  anywhere on the machine, such as at `/`.
- Naming a link is asking for what it points at. Naming a folder is not
  asking for what the links in it point at.

Consequences:

- A file that can only be reached through a link is not searched, with no
  word about it. It is searched by naming the link as well, as in
  `minigrep -r foo tree tree/link`.
- A link that points at nothing is passed over under a folder, and reported
  as `No such file or directory` when it is named.
- There is no flag to follow links. grep has `-R` for that; if it is added,
  `walkdir` can follow links and reports a loop as an error.
- `walkdir` does all of this with its defaults, and `ignore`'s walker has the
  same ones: it follows a link it is started on and no other. So the walker
  swap does not change this, and the folder tests would fail if it did.

## Crates

| Crate | Used for |
|---|---|
| `regex` | Matching, through `regex::bytes`. |
| `clap` (derive) | Argument parsing, `--help`, usage errors (exit code 2). |
| `walkdir` | Folder walking, until ignore rules are added. |
| `ignore` | Globs for file names. Later: ignore rules and file-type filters. |
| `termcolor` | Coloured output. |
| `anyhow` | Error context at the top level, such as the file path on I/O errors. |
| `assert_cmd`, `predicates`, `tempfile` | End-to-end tests. |

### walkdir first, ignore later

Folder walking starts on `walkdir`. `ignore`'s walker comes in at the stage
where ignore rules are added, and replaces `walkdir` then. Until then only
its glob matcher is used.

Reasons:

- The default is to search everything that is not hidden. With `walkdir`
  that is one test on a name, and nothing has to be switched off.
- `ignore` enables six filters by default (hidden files, `.gitignore`,
  `.ignore`, parent directories, global git excludes, `.git/info/exclude`).
  Only the first is wanted. Missing one of the others would skip files
  silently, which is the worst kind of bug in a search tool.
- The cost is one small rewrite later. `ignore` uses `walkdir` underneath, so
  symlink handling, loop detection, depth limits and sorting by file name
  behave the same after the swap.

Consequences:

- `walkdir` types stay inside the one walking function in `walk.rs`, so the
  swap stays small.
- The include and exclude globs came before ignore rules, so they use a
  glob matcher from `ignore` on the names of the files `walkdir` hands out.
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

## Binary files

An input is binary from its first NUL byte on. No line is printed from there
on. When a line is selected there, the search of that input ends, and one
line on stderr stands in for the lines:

```
minigrep: target/debug/minigrep: binary file matches
```

That holds for an input that was named: a file on the command line, or
standard input. A binary file found under a folder is passed over without a
word, as set out in "Under a folder" below.

How a binary input is detected:

- The first chunk read is looked through for a NUL before any line is
  handled. If it holds one, the whole input is binary, also the lines before
  the NUL. The first chunk of a file is its first 8 KiB, which is the size of
  the read buffer. The first chunk of a pipe is what its first read gave,
  which can be less.
- After the first chunk each line is looked at as it is read. The input is
  text up to the first line that holds a NUL, and the lines selected before
  that line are printed. From that line on it is binary.
- Only a NUL counts. Bytes that are not valid UTF-8 and control characters
  do not make an input binary.

What is printed:

- The message has the form of the message about a file that cannot be read,
  and like it is written after the lines of the files before it. An input
  gets it once. Standard input is named `(standard input)`.
- It is not an error. The exit code is 0, as for any selected line.
- A binary input with no selected line prints nothing, and counts as no
  match.
- With `-v` the selected lines are the ones that do not match, here as
  everywhere, so the message then means that the input has such a line.
- `-c`, `-l` and `-q` take a binary input as any other and print no message.
  None of them prints a line of the file. The count is of lines that end in
  `\n`, as in a text file.
- The rest of a binary input is not read once it has its message.

This is what grep does, down to the wording, apart from what counts as
binary: grep also takes a file as binary when it is not valid text in the
encoding of the locale.

Reasons:

- A NUL is the test git and ripgrep use. Text has none in UTF-8 or in any
  encoding that keeps ASCII as it is, and nearly every program, object file,
  archive and image has one near the start.
- Invalid UTF-8 cannot be the test. Text in other encodings is searched and
  printed on purpose, as set out in "Bytes throughout".
- Looking through the first chunk catches a format whose first line has no
  NUL. A PNG file starts with the line `\x89PNG\r\n`, and going by lines
  alone would print it.
- Looking at no more than the first read keeps `tail -f log | minigrep foo`
  printing each line as it comes. Waiting for a set number of bytes would
  hold the first lines back.
- Looking at each line after that makes it certain that a line with a NUL in
  it is never printed.
- A match in a binary file is said, not dropped. Which object file holds a
  name can be the very thing that is looked for.
- The message goes to stderr so that stdout holds nothing but lines of the
  files, and stays fit for the next tool in a pipe.

Consequences:

- A file of bytes that are not text but has no NUL, such as a short
  compressed file, is taken as text, and a line of it that matches is
  printed as it is.
- A text file with a stray NUL in it, and any UTF-16 file, gets the message
  and its lines cannot be printed. `-c` and `-l` still work on it. grep has
  `-a` to search such a file as text; that is an open item in `FEATURES.md`.
- A binary file that is named always gets its message when it matches.
  There is no flag to pass over it, as grep's `-I` does.
- Something on stderr no longer means that something failed. The exit code
  says that.
- In a file that turns binary after the first chunk, lines can be printed
  and the message given as well.
- `search()` in `search.rs` says which of three things it found: nothing, a
  selected line, or a selected line in binary input. `main.rs` writes the
  message, as it does the ones about files that cannot be read.

### Under a folder

A binary file that `-r` finds under a folder is passed over without a
message. `--binary` makes the folder search take binary files as it takes a
file that is named: searched, and reported when one matches.

- A file with a NUL in its first chunk is not searched at all. Nothing is
  printed for it in any mode: no line, no message, no count with `-c` and no
  name with `-l`. It is no match for `-q` or for the exit code, also with
  `-v`.
- A file that turns binary after its first chunk is searched up to the first
  line with a NUL in it. The lines selected before that line are printed,
  and the search of the file ends there with no message. `-c`, `-l` and `-q`
  go by the whole of such a file, as they do when it is named.
- A binary file that is named on the command line is searched and reported
  as before, with `-r` or without: `minigrep -r foo target/debug/minigrep`
  says `binary file matches`. So is standard input.
- Without `-r` no folder is searched, and `--binary` changes nothing.

Reasons:

- A folder search of a source tree goes through its build output, where
  nearly every file is binary. Searching this repository for `fn` gave 274
  messages, all from `target`, next to a few hundred lines of text.
- Naming a file is asking about it, so a named file keeps its message. The
  rule is the one for hidden files: what is found is filtered, what is named
  is not.
- A file that is not searched has no count. A `0` for each object file would
  be the noise over again with `-c`.
- It is what ripgrep does, and `--binary` is ripgrep's name for the flag.

Consequences:

- A match in a binary file under a folder is missed with no word about it,
  unless `--binary` is given. With hidden files this is the second place
  where minigrep leaves out a file that `grep -r` would search.
- The exit code is 1 when the only matches under a folder are in binary
  files.
- A folder search is faster for it: a binary file is read no further than
  its first chunk, where before `-c` read it to the end.
- `grep -I` is close to this, but gives a binary file a count of `0` with
  `-c`.
- `walk.rs` says of each file whether it was named or found, and `main.rs`
  picks the search options by that. `search.rs` is told what to do about
  binary input, and still never sees a path.

## Context lines

`-A NUM` (`--after-context`) prints the NUM lines after each selected line
with it, `-B NUM` (`--before-context`) the NUM lines before it, and `-C NUM`
(`--context`) both. Flags and output are grep's.

```
$ minigrep -n -C 1 fish pond.txt
2-mud
3:one fish
4-frog
--
7-lily
8:two fish
9:red fish
10-duck
```

A line that is printed for being near a selected line, and is not one
itself, is a context line.

- A context line has `-` where a selected line has `:`, after the file name
  and after the line number: `pond.txt-2-mud` next to `pond.txt:3:one fish`.
  In everything else it is printed like a selected line, byte for byte.
- A line is printed once, at the place it has in the file, however many
  selected lines it is near. A selected line is printed as one, also when it
  is in the context of another.
- The lines after a selected line are counted from the last one: with
  `-A 2`, two selected lines in a row are followed by two context lines.
- Context ends at the start and at the end of the file. It never reaches
  into another file.
- With `-v` the selected lines are the ones that do not match, so the
  context lines are ones that do.
- With `-c`, `-l` and `-q` no line is printed, and the three flags change
  nothing.

The lines that are printed fall into groups. A group is a run of lines that
follow each other in one file with none left out.

- A line of `--` comes between two groups. There is none before the first
  group or after the last.
- Two groups that touch or overlap are one group. No line was left out
  between them, so there is no `--`.
- The groups of two files are two groups, also when one ends with the last
  line of its file and the next starts with the first line of the next file.
  A file that prints nothing has no group.
- A message on stderr, about a file that cannot be read or a binary file
  that matches, is no group and gets no `--` of its own.

The flags:

- `-A` and `-B` win over `-C`, each for its own side and in any order:
  `-C 2 -A 0` is two lines before and none after. Of one flag given several
  times the last counts.
- NUM is a whole number, 0 or more. Anything else is wrong usage, reported
  before any input is read, with exit code 2:
  `minigrep: invalid value 'x' for '--after-context <NUM>': not a number of lines; try 'minigrep --help'`.
- A NUM too big to hold stands for every line there is.
- `-NUM` is short for `-C NUM`, as in grep: `minigrep -2 fish` is
  `minigrep -C 2 fish`. It is `-C` in everything: `-A` and `-B` win over
  it, and of `-2` and `-C 3` the one that comes last counts.
- The digits can stand among other short options, before them or after, as
  in `-2n` and `-n2`. Digits in a row are one number, so `-12` is twelve
  lines. Digits that something stands between are two numbers, and the
  last counts: `-1n2` is two lines.
- A `-2` that is the value of an option is that value, and not context:
  `-e -2` searches for `-2`, and `-A -2` is wrong usage. So is one after
  `--`, where it is the pattern or a file.
- With a NUM of 0 no context line is printed, but the `--` is: it then
  stands wherever lines were left out between two selected lines. So
  `-A 0` is not the same as no flag.

Binary input has no context lines, since none of its lines is printed.

- An input that is binary from its start prints nothing with these flags,
  as without.
- In an input that turns binary after its first chunk, context ends before
  the first line with a NUL. The lines after a selected line are printed up
  to there. The lines before a selected line in the binary part are not
  printed, though they are text: that line gets the message, or nothing
  under a folder, and no group.

All of this is what grep does, apart from binary input, which follows
"Binary files", and from these:

- grep turns down a `-NUM` of more than some twenty digits as an invalid
  context length. minigrep takes it as it takes such a `-C`: as every line
  there is.
- `-NUM` is not looked for in an argument that is not valid UTF-8. Digits
  in one group with a pattern that is not, as in `-2e` with the bytes of
  the pattern right behind it, are wrong usage. Written `-2 -e` they work.
  This is an open item in `FEATURES.md`.
- grep has `--group-separator=SEP` and `--no-group-separator`. minigrep
  always writes `--`. This is an open item in `FEATURES.md`.
- grep's message for a NUM that is wrong is
  `grep: x: invalid context length argument`. minigrep's has the form of
  its other messages about wrong usage.
- grep takes spaces before the number, as in `-A ' 1'`. minigrep does not.

How it is built:

- `cli.rs` writes each `-NUM` out as `--context=NUM` before clap sees the
  arguments. clap has no way to declare an option that is a number. Which
  options take the next argument as their value is asked of clap's own
  description of the command line, so that the two cannot drift apart.
- `search.rs` decides which lines are printed and as what. It holds on to
  the last NUM lines that were not printed, to print them when a selected
  line comes, and counts down the lines still to print after one.
- `printer.rs` writes the `--`. It knows the number of the line it wrote
  last from the file being searched, and whether it has written a line from
  any file. A line whose number does not follow on the last one gets `--`
  before it, unless it is the first line of the run.

Reasons:

- The lines before a selected line are held in memory, not read again. The
  input can be a pipe, which cannot be read twice.
- A line is held by swapping its buffer for a spare one, so holding it
  copies nothing.
- The printer is the one place that sees the lines of every file. The
  search sees one input at a time and never a path, so only the printer
  can tell that a group is not the first of the run.
- Going by line numbers leaves one rule for what a group is. The search
  does not say where a group starts, so the two cannot disagree about it.

Consequences:

- With none of the three flags nothing is held and no `--` is written. The
  search does what it did before.
- Memory use goes with NUM lines, not with the file. `-B` with a huge NUM
  holds a file with no selected line whole.
- The printer has to be handed the lines of a file in the order they have
  in it, with their numbers. It is, as long as the search is line by line.
- A script that reads the output cannot tell a context line from a selected
  line whose text starts like a prefix, such as a file named `a-1`. This
  is so in grep too.

## Only the matching parts

`-o` (`--only-matching`) prints the parts of a line that match in place of
the line, each part on a line of its own. Flag and output are grep's.

```
$ cat rhyme.txt
one fish, two fish
two birds
red fish
$ minigrep -o -n '[a-z]+ fish' rhyme.txt
1:one fish
1:two fish
3:red fish
```

- Each part has the prefix its line would have: the file name and the line
  number, under the same rules. A line with three parts is three lines of
  output with the same line number.
- The parts of a line are found from left to right. Each is looked for from
  the end of the one before it, so no two overlap: `aa` has two parts in
  `aaaaa`.
- A part is never empty. A line that matches without any text, as every
  line does for `x*` or the empty pattern, is selected and prints nothing.
- `^`, `$` and `\b` go by the whole line, not by where the last part ended:
  `^a` has one part in `aaa`.
- A part is printed with the bytes it has in the file, followed by `\n`.
  As in grep, the `\r` of a line that ends in `\r\n` is part of the line:
  a part that reaches it is printed with it, as `fish\r` for `fish.*`, and
  a part that stops short of it, as for `fish`, without.
- `-i` and `-F` work as they do for whole lines. The part is printed as the
  file has it, not as the pattern does.
- With `-c`, `-l` and `-q` no line is printed, and `-o` changes nothing. The
  count is of lines, not of parts.
- The exit code is as without `-o`: 0 when a line was selected, also when
  nothing was printed for it.
- No part of a binary line is printed. A binary file that matches gets its
  message, as without `-o`.

With several patterns the next part is the one that starts first on the
line, whichever pattern found it. Of the parts that start at the same place
the longest is taken. So `-e fish -e 'red fish'` prints `red fish`, in
either order.

### With `-v` and with context

One rule covers both: `-o` prints, of each line that would be printed
without it, the parts that match, and nothing of a line that has none. What
is a selected line, what is a context line and where the `--` goes are all
as without `-o`.

- With `-v` the selected lines are the ones that do not match, so no part
  of them does. `-o -v` prints nothing. The exit code still goes by the
  selected lines: 0 when a line does not match, 1 when every line matches.
- With `-A`, `-B` or `-C` and no `-v`, the context lines are ones that do
  not match, so nothing is printed of them. The `--` between groups stays,
  and the groups are the ones the context lines make: with `-C 1`, matches
  on lines 8 and 10 are one group, and there is no `--` between them.
- With `-v` and context together, the context lines are ones that match,
  and their parts are printed, with `-` in the prefix as on any context
  line. `-o -v -C 1 fish` prints the `fish` of every line that is next to a
  line without one.
- A `--` can come with nothing before it or after it, when the lines of a
  group have no parts. `-o -v -A 0 fish` prints nothing but lines of `--`.

All of this is what grep 3.11 does, checked against it. Its manual says
that `-A`, `-B` and `-C` have no effect with `-o` and give a warning; the
program prints the `--` and no warning.

Where `-o` differs from grep:

- Within one pattern the part is the match the `regex` crate gives, which
  for an alternation is the first branch that matches. grep takes the
  longest: for `a|ab` on `ab`, minigrep prints `a` and grep `ab`. Written
  as two patterns, `-e a -e ab`, both print `ab`.
- A lazy repetition gives shorter parts: `<.*?>` prints `<a>` and `<b>` of
  `<a> <b>`. grep has no lazy repetition without `-P`.

How it is built:

- `matcher.rs` finds the parts of a line: the places of the matches that
  are not empty. With several patterns it keeps the next part of each and
  looks for one again only when the search has gone past its start.
- `search.rs` asks for the parts of each line it prints, when the printer
  wants them, and hands them to the printer with the line. It asks only
  for a line that matches: a selected line without `-v`, a context line
  with it.
- `printer.rs` is what `-o` is an option of. It wants the parts of a line
  for `-o` and to colour them, and with `-o` writes each part with the
  prefix of its line. A line with no parts is still handed over, so that
  the `--` goes where it would without `-o`.

Reasons:

- One rule for `-v` and for context is less to keep in mind than a case for
  each, and it is what grep does. A script written for `grep -o` gets the
  same output.
- The longest of the parts that start together makes the output the same
  whatever order the patterns were given in.
- A part keeps a `\r` that it reaches, because the `\r` is part of the line
  for matching, and a part is what matched. Leaving it out would print
  nothing at all for a pattern that matches only the `\r`. The cost is that
  such parts from a file with `\r\n` endings do not `sort` and `uniq`
  together with the same text from a file without.
- The places of the matches are what colouring them needs too, so the
  matcher's part of this is not for `-o` alone.

Consequences:

- `-o` with `-v` is of no use without context, and prints nothing without
  saying so.
- With context flags the output of `-o` has `--` lines in it, which a
  script that counts the lines has to leave out.
- A line that matches is searched twice with `-o`: once to see whether it
  is selected, and once for its parts.
- With several patterns and `-o`, a pattern is searched for again after
  each part that overlaps one of its own.

## A limit on the selected lines

`-m NUM` (`--max-count`) ends the search of an input once NUM of its lines
have been selected. The rest of the input is not read. Flag and behaviour
are grep's.

```
$ minigrep -m 2 -n fish pond.txt
3:one fish
8:two fish
```

- Each input has a limit of its own: each file on the command line, each
  file under a folder, and standard input.
- The last selected line is printed like the ones before it. With `-o`,
  every part of it is.
- An input with fewer than NUM selected lines is searched to its end, as
  without the flag.
- With `-c` the count is of the lines selected up to the limit, so it is
  never above NUM. A count of NUM says that there are NUM or more.
- With `-v` the selected lines are the ones that do not match, here as
  everywhere. The search ends after NUM lines that do not match, and `-c`
  counts those.
- `-l` and `-q` end the search at the first selected line, so a NUM of 1 or
  more changes nothing for them.
- The exit code is as without the flag: 0 when a line was selected.

### The lines after the last selected line

With `-A` or `-C` the lines after the last selected line are still printed:
as many as were asked for, or as many as the input has left. The input is
read as far as the last of them and no further.

```
$ minigrep -m 2 -n -A 2 fish pond.txt
3:one fish
4-frog
5-newt
--
8:two fish
9-red fish
10-duck
```

- They are context lines whatever is on them. Once the limit is reached no
  line is looked at to see whether it is selected, so `red fish` above has
  `-` like the line after it, though it matches.
- There are no more of them than `-A` asks for. A line among them that
  matches does not start the count again, as a selected line would.
- With `-v` it is the same the other way round: a line that does not match
  is printed as a context line after the limit.
- With `-o` they are taken as any context line is: nothing is printed of
  them, or with `-v` their parts that match. So of a line that matches after
  the limit, `-o` prints nothing.
- The lines before a selected line are not changed by the limit.
- They end before the first line with a NUL, as all context does.

### The number

- With a NUM of 0 no line can be selected, and the run ends at once with
  exit code 1, before any input is opened. Nothing is printed, also no
  count with `-c`, and a file that does not exist is not reported.
- A pattern or a glob that cannot be used, and wrong usage, are still
  reported with `-m 0`, with exit code 2.
- A NUM below 0 is no limit, which is the default. The last `-m` counts, so
  `-m -1` takes back one given earlier, such as in an alias.
- A NUM too big to hold is no limit.
- Anything that is not a whole number is wrong usage, reported before any
  input is read, with exit code 2:
  `minigrep: invalid value 'x' for '--max-count <NUM>': not a number of lines; try 'minigrep --help'`.

All of this is what grep 3.11 does, checked against it, apart from these:

- With `-v`, grep selects nothing when NUM is below 0: `grep -v -m -1`
  prints nothing and exits 1. Its manual says that -1 is no limit, and
  minigrep goes by the manual.
- With `-m 0`, grep does not look at the pattern: one that is invalid gives
  exit code 1 and no message.
- When standard input is a file, grep leaves it at the line after the last
  selected one, so that a program run after it can read on from there, as
  in `(grep -m 1 fish; cat) < pond.txt`. minigrep reads its input in chunks
  and has taken more than it used. This is an open item in `FEATURES.md`.
- grep's message for a NUM that is wrong is `grep: invalid max count`.

How it is built:

- `search.rs` counts the selected lines of an input in every mode, and
  leaves its loop when the count reaches the limit. A second, short loop
  prints the lines after the last selected line, with no matching.
- `main.rs` ends the run for `-m 0`, after the pattern and the globs have
  been built and before the first input.

Reasons:

- Not looking at the lines after the limit is what "stop after NUM" means
  and what grep does. Printing a line as selected there would put more
  than NUM selected lines in the output.
- One limit for each input, not one for the run, is grep's, and is what
  "the first match in each file" needs.
- Ending the run for `-m 0` before any input, as grep does, keeps a search
  that cannot find anything from waiting on standard input.
- Reporting a wrong pattern all the same keeps the rule that an invalid
  pattern is always an error.

Consequences:

- In the output of `-m` with `-A`, the `-` on a line after the last
  selected line does not say that the line does not match.
- A search with `-m` is faster on a big file, and can end on a pipe that is
  still open: `tail -f log | minigrep -m 1 error` ends at the first line
  with `error`.
- `-m 0` gives exit code 1 also when a file does not exist, where every
  other search gives 2.

## Colour

`--color=WHEN` says when the output is coloured. `--colour` is the same
flag.

- `auto` colours the output when it goes to a terminal. It is the default,
  and what `--color` with no value means.
- `always` colours it wherever it goes, as in
  `minigrep --color=always fish pond.txt | less -R`.
- `never` does not colour it.

With `auto`, a terminal is not enough when the environment says that it
takes no colours:

- `TERM` is `dumb`, or is not set at all.
- `NO_COLOR` is set, to anything, also to nothing.

`always` colours all the same. It was asked for on the command line, and
the environment was not.

The value has to come after `=`. `--color always` is `--color` followed by
the pattern `always`, as in grep. A value that is not one of the three is
wrong usage, with exit code 2:
`minigrep: invalid value 'sometimes' for '--color[=<WHEN>]' [possible values: auto, always, never]; try 'minigrep --help'`.
Of several `--color` flags the last counts.

### What is coloured

The pieces and their colours are grep's.

| Piece | Colour |
|---|---|
| A part of a line that matches | Bold red |
| A file name | Magenta |
| A line number | Green |
| The `:` or `-` after a file name or line number, and the `--` between groups | Cyan |

Nothing else is: not the rest of a line, not the `\n` that ends it, not a
count, and not a message on stderr.

- The parts that are coloured are the ones `-o` prints: none empty, none
  overlapping, and with several patterns the one that starts first, or the
  longest of the ones that start together.
- A file name is coloured wherever it is printed: before a line, before a
  count with `-c`, and on a line of its own with `-l`.
- `(standard input)` is a file name like any other.

Context lines, `-v` and `-o` follow from one rule, which is the rule of
`-o`: a selected line is taken to match unless `-v` is given, and a context
line is taken to match only if it is.

- A context line has its prefix coloured like that of a selected line,
  with the `-` in cyan where the selected line has its `:`. Its text has
  no colour, since it does not match.
- With `-v` the selected lines are the ones that do not match, so their
  text has no colour. Only the prefix tells that colour is on.
- With `-v` and context, the context lines are the ones that match, and
  the parts of them that do are coloured bold red, like the parts of a
  selected line without `-v`.
- With `-o` each part is printed in bold red, with a coloured prefix. With
  `-o -v` nothing is printed, in colour or without.
- The lines after the last selected line under `-m` are context lines, and
  their text has no colour, also where it matches.

All of this is what grep 3.11 does, checked against it with the escapes of
both turned into the same marks. These are not grep's:

- The default. grep colours nothing unless `--color` is given, and is
  mostly run through an alias that gives it. minigrep's default is `auto`.
- The escapes. grep writes `ESC[01;31m ESC[K` before a part and
  `ESC[m ESC[K` after it. minigrep writes what `termcolor` does:
  `ESC[1m ESC[31m` before and `ESC[0m` after. The colours on the screen are
  the same.
- `NO_COLOR`. grep's `auto` goes by the terminal and by `TERM` only.
- `GREP_COLORS`, which sets other colours in grep, is not read. This is an
  open item in `FEATURES.md`.

The NO_COLOR convention counts only a value that is not empty. `termcolor`
counts any, so `NO_COLOR=` turns colour off here. This is an open item in
`FEATURES.md` too.
- Inside one pattern an alternation gives the first branch that matches,
  so less of a line can be coloured than in grep. See "Only the matching
  parts".

How it is built:

- `printer.rs` makes the printer for standard output from the `--color`
  value. It asks whether standard output is a terminal, and leaves `TERM`
  and `NO_COLOR` to `termcolor`'s automatic mode. What it gets is a
  buffered writer that either writes the escapes or drops them.
- The printer sets a colour before each piece and resets after it. On a
  writer that drops the escapes these calls do nothing.
- `search.rs` asks the printer once for each input whether it wants the
  parts of the lines. It does for `-o` and when the writer takes colours.

Reasons:

- `auto` as the default gives colour where it helps and plain output
  wherever another program reads it, with no flag and no alias.
- grep's colours are the ones people already read search output in.
- Whether to colour is known in one place, the writer. The search does
  not have an option of its own that could say something else.
- The parts are found only when they are used, since finding them is a
  second search of each line that matches.

Consequences:

- With colour on, a line that matches is searched twice. Output to a pipe
  or a file, where speed counts most, is not coloured and pays nothing.
- With `--color=always` the output is no longer the bytes of the file:
  escapes stand in it. That is what was asked for.
- A file name or a line that holds escapes of its own is written as it is,
  with colour or without.
- `-v` without context looks nearly the same with colour as without.
- `main.rs` no longer names `termcolor`.

## Pattern syntax

A pattern is handed to the `regex` crate as it was typed, so the syntax is
that crate's. minigrep adds none of its own and translates nothing, beyond
taking a newline in the argument as the end of one pattern and the start of
the next (see "Several patterns" below). A pattern is matched against one
line at a time, without the line's `\n`.

These are the parts minigrep counts on. Each has a table of cases in
`matcher.rs` and one end-to-end test.

- **Wildcard.** `.` matches any one character. A character outside ASCII is
  one character, though it is several bytes.
- **Repetition.** `*`, `+`, `?`, `{n}`, `{n,}` and `{n,m}` apply to the one
  item before them: a character, a class or a group. A `?` after any of them
  makes it lazy, which does not change which lines are selected. It does
  change what `-o` prints.
- **Anchors.** `^` and `$` are the start and the end of the line. `$` matches
  before the `\n` that ends the line, which is taken off before matching,
  and at the end of a last line that has none. A `\r` is part of the line
  wherever it stands, as in grep, also before the `\n`. See "Lines that end
  in `\r\n`" below. `\b` and `\B` are a word boundary and its opposite,
  `\<` and `\>` the start and the end of a word.
- **Character classes.** `[abc]`, `[^abc]`, `[a-z]`, the Perl classes `\d`,
  `\w`, `\s` and their negations `\D`, `\W`, `\S`, the POSIX classes inside
  brackets such as `[[:alpha:]]`, and Unicode classes such as `\p{Greek}`.
  The Perl classes and `\b` follow Unicode: `\d` matches a digit of any
  script and `\w` a letter of any script. The POSIX classes are ASCII only,
  so `[[:digit:]]` matches the same as `[0-9]`.
- **Alternation.** `a|b` matches either branch. A branch is everything up to
  the `|`, so `^cat|dog$` is `^cat` or `dog$`. Where both match at the same
  place, the first is the match, which shows in what `-o` prints.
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
- Of two branches of an alternation that match at the same place, the first
  is taken, where grep takes the longer. The same lines are selected, and
  `-o` can print a shorter part. See "Only the matching parts".

### Lines that end in `\r\n`

A line ends at its `\n`, and nothing else is taken off it before matching.
The `\r` of a line that ends in `\r\n`, as in a file from Windows, is the
last character of the line. This is what grep does.

- `$` does not match before `\r\n`. On a file with the lines `name\r\n` and
  `other\r\n`, `name$` selects nothing and the exit code is 1. `name` and
  `^name` select the first line.
- The `\r` can be matched: `name\r$`, `name.$` and `name\s$` select the
  line.
- `^$` does not match a line that is only `\r\n`. It is not empty.
- `-v` and `-c` follow from which lines match: `-v 'name$'` selects both
  lines of that file, and `-c 'name$'` prints 0.
- With `-o`, and in colour, a part that reaches the `\r` holds it.
- A line is still printed with the bytes it has, `\r\n` and all.

Reasons:

- It is what grep does, so a script gets the same lines and the same exit
  code from both.
- A `\r` is then one thing everywhere: a character of the line, whether
  or not a `\n` follows it.

Consequences:

- A pattern with `$` that is right for a file with `\n` endings selects
  nothing in the same text with `\r\n` endings. It has to allow for the
  `\r`, as in `name\r?$`.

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
line until one matches. For `-o` it finds the parts of a line that any of
them matches, as set out in "Only the matching parts".

Reasons:

- A pattern that is wrong is found on its own, so the message can name it and
  the place in it.
- Joining the patterns into one regex, as `(?:a)|(?:b)`, lets one pattern
  reach into the next: a `(?x)` comment swallows the closing bracket, and a
  group name used in two patterns becomes a duplicate.
- `regex::bytes::RegexSet` would search for all the patterns in one pass, but
  it does not say where a match is, which `-o` needs and highlighting will.
  It stays a candidate for the speed stage.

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
| `src/main.rs` | `main() -> ExitCode`: parse arguments, call `run()`, print errors. `run()` opens and searches the inputs in turn, works out the exit code and treats a broken pipe as a quiet exit. Kept thin. | `anyhow` |
| `src/cli.rs` | The clap `Args` struct, and turning it into plain option structs. | `clap` |
| `src/walk.rs` | The one function that turns the paths on the command line into a sorted stream of inputs to search: standard input, a file that was named or found under a folder, or a folder that could not be read. It decides what `-`, a folder and no path at all stand for, which files under a folder are left out, and says when a folder is all that is searched, which turns the file-name prefix on. It is built once, from options that can hold a glob with a mistake in it. | `walkdir`, `ignore` |
| `src/matcher.rs` | Building the `Matcher` from the pattern argument and flags: one `regex::bytes::Regex` for each pattern. Telling whether a line matches, and which parts of it do. | `regex` |
| `src/search.rs` | All line handling: reading bytes, splitting lines, stripping the line terminator, binary detection, invert, count, context, asking for the parts of a line, the limit on selected lines. | none |
| `src/printer.rs` | Output: `path:line:text`, the parts of a line each on a line of its own, the `--` between groups, headings, colour and when to use it, writing bytes. | `termcolor` |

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
- `search.rs` says of each line it hands the printer whether it is selected
  or context. Where the `--` goes is the printer's to work out.
- The printer says whether it wants the parts of a line that match, and
  `search.rs` finds them only then.
- Only `printer.rs` names `termcolor`. It makes the printer for standard
  output, and decides there whether to colour.
- `walk.rs` opens no file and reads a folder only when the search gets to
  it, so `-q` can stop the walk. `main.rs` opens the files it is handed.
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
  `std::io::IsTerminal` does that, in `printer.rs`.
- **Broken pipes.** `minigrep foo | head` exits quietly. All output goes
  through one buffered writer, and a broken-pipe error ends the run. The exit
  code is 0, because a line had matched or nothing would have been written.
  With `-c` the line that could not be written may be a count of 0; the exit
  code is 0 then too, so that there is one rule for a closed pipe. It is 2 if
  a file had already failed by then.
  grep is killed by `SIGPIPE` instead, which Rust can only restore through
  `libc`.
- **Binary detection.** A NUL byte in the first chunk read marks a file as
  binary, and so does one in a line read after that. See "Binary files".
- **Line splitting.** `read_until(b'\n', ...)` into a reused buffer. `memchr`
  and `bstr` are not direct dependencies.

## Testing

### Unit tests, inside the modules

Unit tests never touch the disk and never start a process.

- `search.rs` has the most: last line without a newline, CRLF, empty file,
  line numbers, invert, count, binary detection, invalid bytes passing
  through, the context cases (overlapping windows, adjacent matches, start
  and end of file, the `--` separator), `-o` alone, with invert and with
  context, and `-m`: where reading stops, the count, invert, and the lines
  after the last selected line. Input is in-memory bytes.
- `printer.rs`: with and without file name and line numbers, context lines,
  where the `--` comes within a file and between files, the parts of a line
  and a line with none, several matches on one line.
  `termcolor::NoColor<Vec<u8>>` gives plain output and
  `termcolor::Ansi<Vec<u8>>` gives the exact escape bytes.
- `matcher.rs`: a table of flag-to-behaviour cases, a table of cases for each
  part of the pattern syntax, what matches on a line that is not valid UTF-8,
  invalid patterns returning their place and reason, several patterns in
  one argument, and plain text with `-F`: each special character taken as
  itself, with `-i`, and with bytes that are not valid UTF-8. The parts of a
  line: left to right, none empty or overlapping, anchors, and which part
  comes next with several patterns.
- `cli.rs`: clap's `debug_assert()` on the argument definition, and a few
  `try_parse_from` cases for defaults and conflicting flags, such as `-C`
  with `-A`. For `-NUM`: what the arguments are rewritten to, and which
  digits are left alone.
- `walk.rs`: tables of cases for the globs: what a glob matches, each part
  of the syntax, the globs that cannot be used, and which files are searched
  when `--include` and `--exclude` come together. The walking itself has no
  unit tests, since it needs a disk, and is covered end to end.
- `main.rs` has no unit tests. It is covered end to end.

### End-to-end tests, running the binary

These cover what only a real process can show. Each user-visible behaviour
gets one test; combinations stay in the unit tests.

- Exit codes 0, 1 and 2, including exit 2 when one file fails and the others
  are searched.
- stdout and stderr separation.
- Stdin, with no path and with `-`.
- Binary files: the message in place of the lines, a NUL on either side of
  the end of the first chunk, and `-c`, `-l` and `-q` left as they are. Under
  a folder: passed over in every mode, reported with `--binary`, and
  reported when named.
- One smoke test per flag, proving it is wired from the command line to the
  output.
- One test per part of the pattern syntax, proving the pattern reaches the
  regex the way it was typed.
- Folder search: recursion, hidden files left out and taken in with
  `--hidden`, a hidden path given directly, git-ignored files included,
  `--include` and `--exclude` alone, repeated and together, a file given
  directly, no path at all, file-name prefixes, sorted order,
  symlinks named and found, a socket, a folder that cannot be read, and the
  file the output goes to. These tests stay unchanged through the `walkdir` to
  `ignore` swap.
- Context lines: each of `-A`, `-B` and `-C`, the prefixes of a context
  line, the `--` between groups and between files, groups that touch, a NUM
  of 0, standard input, a folder, a file that turns binary, and a NUM that
  is not a number.
- `-o`: several parts on a line, the prefixes, several patterns, a line
  that matches without any text, and what it does with `-v`, with context
  and with both.
- `-m`: the limit for each input, with `-c`, `-v` and `-o`, the lines after
  the last match with `-A`, a NUM of 0, a NUM below 0, a NUM that is not a
  number, and standard input that stays open after the last line read.
- Colour: no escapes when piped, with no flag and with `auto`, none with
  `never`, and with `--color=always` the escapes of each piece: parts,
  file names, line numbers and separators, on context lines, with `-v`,
  with `-o`, with `-c` and with `-l`.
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

Turning colour on because stdout is a real terminal, and `NO_COLOR` and
`TERM` turning it off again there. There is no pty crate, so tests only see
piped output. Both were checked by hand, with minigrep run on a
pseudo-terminal.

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
- **Skipping git-ignored files by default.**

## Not decided yet

- Whether search becomes parallel, and how. Search is single-threaded until
  the speed stage, and parallel search is looked at there. The walker is still
  `walkdir` at that stage, which has no parallel walker, so it would mean
  worker threads from the standard library fed by the single-threaded walk.
  `ignore`'s parallel walker only becomes an option after the walker swap.
  Either way the output order must not change.
