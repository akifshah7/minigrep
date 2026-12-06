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
| `src/main.rs` | `main() -> ExitCode`: parse arguments, call `run()`, print errors. `run()` opens and searches the inputs in turn, works out the exit code and treats a broken pipe as a quiet exit. Kept thin. | `anyhow` |
| `src/cli.rs` | The clap `Args` struct, and turning it into plain option structs. | `clap` |
| `src/walk.rs` | The one function that turns the paths on the command line into a sorted stream of inputs to search: standard input, a file that was named or found under a folder, or a folder that could not be read. It decides what `-`, a folder and no path at all stand for, which files under a folder are left out, and says when a folder is all that is searched, which turns the file-name prefix on. It is built once, from options that can hold a glob with a mistake in it. | `walkdir`, `ignore` |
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
  binary, and so does one in a line read after that. See "Binary files".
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
- **Skipping git-ignored files by default.**

## Not decided yet

- Whether search becomes parallel, and how. Search is single-threaded until
  the speed stage, and parallel search is looked at there. The walker is still
  `walkdir` at that stage, which has no parallel walker, so it would mean
  worker threads from the standard library fed by the single-threaded walk.
  `ignore`'s parallel walker only becomes an option after the walker swap.
  Either way the output order must not change.
