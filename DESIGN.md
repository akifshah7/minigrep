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
  starts with a dot, unless `--hidden` is given. It leaves out what git
  ignores too, unless `--no-ignore` is given. See "Ignore rules" below.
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
  read and the inputs after it are not opened, apart from files under a
  folder that another thread was already searching. The exit code is then
  0, even if an input before it could not be read. That input still gets
  its message on stderr. With no selected line the exit code is 1, or 2 if
  an input failed. `-q` wins over `-l` and `-c`. All of this is what grep
  does.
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
- A match can be any part of a line, unless `-w` asks for whole words or
  `-x` for whole lines. The details are in "Whole words with `-w`" and
  "Whole lines with `-x`" below.
- An input is searched to its end, unless `-m` sets a limit on its selected
  lines, or `-l` or `-q` needs only the first. The details are in "A limit
  on the selected lines" below.
- The output is coloured when it goes to a terminal, and not when it goes
  to a pipe or a file. `--color` changes that. The details are in "Colour"
  below.

## Searching folders

`-r` (`--recursive`) makes a folder given as a path stand for the files
under it, to any depth. Flag and behaviour are those of `grep -r`, apart from
the order and from hidden files, binary files and what git ignores, which
are left out.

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
- Under a folder what git ignores is left out, unless `--no-ignore` is
  given. See "Ignore rules".
- A path under a folder is printed as the folder was given, with the way
  down to the file added: `tree/sub/a.txt` for `tree`, `./tree/sub/a.txt`
  for `./tree`.
- Slashes in a row at the end of the folder are one slash in those paths,
  as in grep: `tree/sub/a.txt` for `tree//`, and `./a.txt` for `.//`.
  Slashes in a row anywhere else are printed, as in grep:
  `tree//sub/a.txt` for `tree//sub`. `walk.rs` cuts them off before the
  folder is walked, by the rule grep has: `//` alone is left as it is,
  and `///` is `/`. A path that is not valid UTF-8 can be cut on Unix
  only.
- A message about the folder itself names it as it was given, as in
  grep: `minigrep: locked//: Permission denied`. So does every message
  about a path that is not a folder, and about a folder without `-r`.
- A folder that cannot be read is reported like a file that cannot be read.
  The rest of the tree is still searched and the exit code is 2. A folder
  with no files in it, or none that match, is no error and prints nothing,
  also with `-c`.
- With `-q` the walk ends at the first selected line. The folders after it
  are not read, apart from the few that the walk was ahead by. See
  "Searching on several threads".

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
- Build output in a folder such as `target` is not hidden. It is left out
  where git ignores it: see "Ignore rules".
- The test is on the name only, on every system. The hidden attribute of
  Windows plays no part.
- `ignore`'s walker has a filter for hidden names, with the same rule for a
  path it is started on. It is not used. With it, a line such as `!.env` in
  a `.gitignore` brings a hidden file back, and here only `--hidden` does
  that. The test on the name is minigrep's own, as it was on `walkdir`.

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
- The globs come on top of the other filters. A hidden file is left out
  unless `--hidden` is given, a binary file unless `--binary` is, and an
  ignored file unless `--no-ignore` is, also when a glob to include matches
  its name.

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
  `--exclude-dir`, which is an open item in `FEATURES.md`, or a line in an
  ignore file.
- A glob cannot pick files by the folder they are in. The folder is named
  as the path to search.
- The globs are quoted on the command line, as in `--include '*.rs'`.
  Unquoted, the shell puts the names of matching files in their place.
- `walk.rs` holds the globs, built once before the search starts, in a
  `Walk` that the inputs are asked of.
- The walker is `ignore`'s now, and the globs are still a test on the name
  of each file it hands out.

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
  `ignore`'s walker can follow links and reports a loop as an error.
- `ignore`'s walker does all of this with its defaults, as `walkdir` did: it
  follows a link it is started on and no other. The walker swap did not
  change this, and the folder tests would have failed if it had.

### Ignore rules

A folder search leaves out the files and folders that git ignores.
`--no-ignore` makes the search take them in like any other.

```
minigrep -r fish .
minigrep -r --no-ignore fish .
```

The rules are read where git reads them:

- `.gitignore` files: in the folder that is searched, in the folders under
  it, and in the folders above it up to the top of the git repository.
- `.git/info/exclude` in the repository.
- The file git has for all the repositories of one user. It is the one that
  `core.excludesFile` names in `~/.gitconfig` or in
  `$XDG_CONFIG_HOME/git/config`, and without that setting
  `$XDG_CONFIG_HOME/git/ignore`, which is `~/.config/git/ignore` when the
  variable is not set.

And in one place that is not git's:

- `.ignore` files, in the folder that is searched and in every folder under
  it and above it. One is written like a `.gitignore`, and is what ripgrep
  reads too. Its lines win over git's: `!wanted.log` in a `.ignore` takes
  back in a file that `*.log` in a `.gitignore` leaves out.

What holds for all of them:

- A line means what it means to git. `ignored.txt` is a name at any depth,
  `build/` a folder, `/top.txt` a path from the folder the file is in,
  `*.log` a glob, `!keep.log` takes a file back in, and `#` starts a
  comment. A file further down has the last word under its folder.
- An ignored folder is not read at all, so it cannot fail to be read.
- git's rules count only inside a git repository: where the folder, or one
  above it, has a `.git` in it. They stop at the top of the repository, so
  a `.gitignore` above that says nothing of the files in it. A `.ignore`
  knows of no repository and counts for all that is below it.
- A path named on the command line is searched whatever the rules say:
  `minigrep -r fish target` searches `target`, and
  `minigrep -r fish debug.log` the file. So is the working directory when
  no path is given. Under a path that was named the rules hold again, also
  those of the folders above it.
- Hidden files are a matter of their own. `.git`, `.gitignore` and `.ignore`
  are hidden and left out, with `--no-ignore` too, and `!.env` in an ignore
  file does not bring `.env` back. With `--hidden`, the hidden files that
  the rules do not leave out are searched, and so is the `.git` folder.
- The globs of `--include` and `--exclude` pick among the files the rules
  have left.
- Without `-r` no folder is searched, no ignore file is read, and
  `--no-ignore` changes nothing.
- With `--no-ignore` no ignore file is read, in any of these places.
- Nothing is printed for what is left out, in any mode, and it gets no
  count with `-c`.
- A line of an ignore file that cannot be used gets a warning on stderr:
  `minigrep: tree/.gitignore: line 2: error parsing glob '[z-a]': invalid range; 'z' > 'a'`.
  The reason is the `ignore` crate's wording. The exit code is not changed
  by it: 0 when a line was selected, 1 when none was. The other lines of
  the file count, and the search goes on. The message comes where the
  folder has its place, before the lines of its files. An ignore file in a
  folder above the one that is searched is named by its whole path.

The first plan was to search git-ignored files like `grep -r` does, and to
have a flag to leave them out. That was built, as `--gitignore`, and turned
round on the same day: the rules are gone by unless a flag says not to.

Reasons:

- What git ignores under a source tree is mostly not what is looked for:
  build output and the like. A search of this repository takes 0.003 s,
  and 0.022 s with `--no-ignore`, which goes through the build output in
  `target` and a tree of 6,000 files for timings in `scratch`.
- It is what ripgrep does, and `--no-ignore` is ripgrep's name for the
  flag. grep has nothing of the kind.
- Naming a path is asking for it, as it is for hidden files and binary
  files. `target` is searched by naming it, without a flag.
- One flag stands for every place the rules are read in. Together they are
  what git goes by, and a file that `git status` does not show is not
  expected in the search because of where its rule is written.
- `.ignore` files are read as well because git's rules are about what is
  tracked, and that is not always what is worth searching. A `.ignore`
  says it for the search alone, in either direction.
- Outside a repository git goes by no `.gitignore`, and neither does the
  search. A `.gitignore` in a home folder, kept there as the file for all
  repositories, would else leave files out of every folder below it. It
  is what ripgrep does.
- A line that cannot be used is said, because its rule is not gone by and
  more is searched than the rules ask for. It is no failure, and the exit
  code stays what the search made it. It was 2 at first, and every folder
  search in a repository with such a line then ended with 2, whatever it
  found. Nothing is kept from being searched, and git says nothing about
  such a line at all.
- `ignore`'s walker reads the files and applies the rules. None of it is
  written by hand.

Consequences:

- A match in an ignored file is missed with no word about it, unless
  `--no-ignore` is given. With hidden files and binary files this is the
  third place where minigrep leaves out a file that `grep -r` would search.
- What is searched in a folder goes with files outside it: the ignore files
  of the folders above, and the settings of the user. The same command can
  search more on one machine than on another.
- The rules alone decide, and git is not asked. A file that git tracks
  although a rule matches it, added before the rule was written or with
  `git add -f`, is left out.
- A repository with a line in an ignore file that cannot be used gets the
  warning from every folder search in it, until the line is mended or
  `--no-ignore` is given. With `binary file matches` it is the second
  message on stderr that does not make the exit code 2.
- `walk.rs` hands the warning out in the stream of inputs, as it does a
  folder that cannot be read, and `main.rs` writes it in its place.
- Two things go wrong without a word, since `ignore` says nothing of them.
  An ignore file that cannot be read is taken as empty. And a line that is
  not valid UTF-8 ends the reading of its file: the lines before it count
  and the lines from it on do not. More is searched then, not less. Both
  are open in `FEATURES.md`.
- With no path given, the message about a line names the file as
  `./.gitignore`, where the files are named without `./`. The message about
  a folder that cannot be read has had the same `./` all along. It is open
  in `FEATURES.md`.
- The settings of the user are found through `HOME` and `XDG_CONFIG_HOME`.
  The tests set both.
- The walk costs more with the rules than without: in each folder four
  names are looked for, and each file is tried on the rules of every folder
  above it. On a tree of 6,000 text files of 3 KB in 320 folders, with warm
  caches on four cores, in seconds, best of 40. The rules in play were the
  two lines of the `.gitignore` of this repository, which leave none of the
  files out. "Before" is the walk on `walkdir`, which had no rules:

  | Search | Before | `--no-ignore` | With the rules |
  |---|---|---|---|
  | The walk alone, no file searched | 0.011 | 0.011 | 0.018 |
  | No line matches, `-j 1` | 0.034 | 0.034 | 0.043 |
  | No line matches, four threads | 0.014 | 0.014 | 0.023 |

  With `--no-ignore` no time changed by more than two runs differ. With
  the rules the walk takes 1.6 times as long, so a folder search where
  they leave nothing out is slower than it was: 1.6 times as long on four
  threads, where the walk is most of what is left, and 1.3 times on one.
  The timings under "Searching on several threads" are from before, and
  are those of `--no-ignore` now. It is open in `FEATURES.md`.

## Crates

| Crate | Used for |
|---|---|
| `regex` | Matching, through `regex::bytes`. |
| `clap` (derive) | Argument parsing, `--help`, usage errors (exit code 2). |
| `walkdir` | Nothing now. It walked the folders until ignore rules were added. |
| `ignore` | Folder walking, ignore rules, globs for file names. Later: file-type filters. |
| `termcolor` | Coloured output. |
| `anyhow` | Error context at the top level, such as the file path on I/O errors. |
| `assert_cmd`, `predicates`, `tempfile` | End-to-end tests. |

### walkdir first, ignore later

Folder walking started on `walkdir`. `ignore`'s walker came in at the stage
where ignore rules were added, and replaced `walkdir` then. Until then only
its glob matcher was used.

Reasons:

- The default was to search everything that is not hidden. With `walkdir`
  that is one test on a name, and nothing has to be switched off.
- `ignore` enables six filters by default (hidden files, `.gitignore`,
  `.ignore`, parent directories, global git excludes, `.git/info/exclude`).
  Only the first was wanted then. Missing one of the others would skip
  files silently, which is the worst kind of bug in a search tool.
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

What the swap took:

- One function in `walk.rs` changed, and the folder tests passed as they
  were.
- All six filters are turned off in one call. The five that are ignore
  rules are then turned on together, unless `--no-ignore` is given. The
  sixth, for hidden files, stays off: see "Hidden files".
- `ignore` hands on what its walker says of a folder that cannot be read
  inside an error of its own, worded `IO error for operation on PATH:
  Permission denied (os error 13)`. `walk.rs` takes the error of the
  operating system back out of it, so the message is the one it was.
- With `--no-ignore` the walk takes the time it took on `walkdir`. With
  the rules it takes longer. See the timings in "Ignore rules".
- `walkdir` is still named in `Cargo.toml`, and nothing in `src/` uses it.
  `ignore` uses it underneath, so it is built either way.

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
  that line are printed. From that line on it is binary. Lines that are
  passed over in a block are looked through in the same way.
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
- A `=` right after `-A`, `-B` or `-C` is part of the value, as in grep,
  so `-A=1` is wrong usage. `--after-context=1` is one line.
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
  looks for one again only when the search has gone past its start. With
  eight patterns or more it first asks which of them match the line, and
  leaves out the others. See "Several patterns".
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
  `-m=1` is that too, as in grep: a `=` right after `-m` is part of the
  value. `--max-count=1` is one line.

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
the next (see "Several patterns" below), and beyond what `-w` and `-x` put
on either side of it (see "Whole words with `-w`" and "Whole lines with
`-x`" below). A pattern is matched against one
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
- `-e=foo` searches for `=foo`, as in grep. A `=` right after `-e` is the
  first character of the pattern, also among other short options as in
  `-ne=foo`. After the long option one `=` is a separator, as in grep:
  `--regexp=foo` searches for `foo`, and `--regexp==foo` for `=foo`.
- clap takes one `=` after a short option as a separator and drops it,
  and has no setting for that. So `cli.rs` writes a `=` right after a
  short option that takes a value twice before clap sees the arguments,
  in the place where it writes out `-NUM`. A pattern that is not valid
  UTF-8 keeps its `=` too. That takes putting an argument together from
  bytes, which is done on Unix only.
- The rule is one for every short option with a value, as in grep. So
  `-A=1`, `-B=1`, `-C=1` and `-m=1` are wrong usage, because `=1` is no
  number. `-j=1` is too, which grep has no word on.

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
`regex::bytes::Regex` for each pattern in them. With more than one pattern
it builds two more things from all of them, so that a line is searched
once however many patterns there are:

- A joined regex, `(?:a)|(?:b)`. It matches a line when any of the
  patterns does, and is what a line is asked about.
- A `regex::bytes::RegexSet`. One search of a line tells which of the
  patterns match it. It is asked before the parts of a line are looked for,
  as set out in "Only the matching parts", so that only the patterns that
  are on the line are searched for there. It is asked only with eight
  patterns or more.
- If the joined regex cannot be built, the set says whether a line
  matches. If the set cannot be built either, the patterns are tried in
  turn until one matches, and all of them are searched for parts.

What a line matches, and which parts of it, is the same in each of these
ways.

Timings by the number of patterns, on a file of 30 MB with lines of 70
bytes, in seconds, best of 9. All patterns but the last are on no line.
The last is `the`, which is on 197,046 of the 450,379 lines, or a regex
that is on about as many. The last column is 16 patterns before there was
a joined regex or a set:

| Search | 1 | 2 | 4 | 8 | 16 | 256 | 16 before |
|---|---|---|---|---|---|---|---|
| `-c`, plain words | 0.043 | 0.045 | 0.049 | 0.048 | 0.056 | 0.060 | 0.228 |
| `-c`, regexes | 0.055 | 0.062 | 0.059 | 0.062 | 0.062 | 0.069 | 0.323 |
| `-c -i`, plain words | 0.051 | 0.076 | 0.085 | 0.065 | 0.077 | 0.112 | 0.398 |
| `-c -v`, no pattern on a line | 0.036 | 0.043 | 0.047 | 0.047 | 0.044 | 0.056 | 0.211 |
| The lines printed | 0.084 | 0.083 | 0.079 | 0.080 | 0.089 | 0.100 | 0.244 |
| `-o` | 0.089 | 0.107 | 0.123 | 0.149 | 0.160 | 0.244 | 0.345 |
| `--color=always` | 0.117 | 0.154 | 0.160 | 0.209 | 0.212 | 0.301 | 0.438 |

With 256 patterns `--color=always` took 1.8 s before. A search where no
pattern or only a rare one is on a line took 0.012 to 0.020 s before and
after, for any number of patterns: blocks were searched for all of them at
once already. The times of one run to the next differ by a tenth.

Reasons:

- A pattern that is wrong is found on its own, so the message can name it and
  the place in it. That is why there is a regex for each pattern as well.
- Joining the patterns into one regex lets one pattern reach into the
  next: a `(?x)` comment swallows the closing bracket, and a group name
  used in two patterns becomes a duplicate. Such a regex is not built, so
  the joined regex is there only for patterns that keep to themselves. In
  its group a pattern keeps its flags.
- The joined regex is asked first because it is the faster of the two. With
  256 patterns of plain text a count took 0.059 s with it and 0.099 s with
  the set.
- The set does not say where a match is, so the parts of a line still come
  from the regex of each pattern. The joined regex cannot give them: of two
  patterns that match at the same place it gives the one that was named
  first, and the part is the longer of the two.
- Asking the set takes about as long as looking for eight patterns that
  are not on the line, one after another: 400 ns for a line of 70 bytes,
  against 50 ns for a pattern. Below eight patterns it would cost more than
  it saves.
- The same joined regex searches blocks, when no pattern has `^` or `$`.
  See "Passing over lines in blocks".

Consequences:

- The search takes a `Matcher` from `matcher.rs`, not a `Regex`.
- Whether a line matches takes one search, whatever the number of
  patterns. With one pattern nothing changes.
- The parts of a line, which `-o` and colours need, cost more with two
  patterns than with one, a little more for each pattern up to eight, and
  no more after that. Only the lines that are printed pay it.
- A pattern that is on the line is still searched for on its own for the
  parts. A line that all of sixteen patterns match is searched sixteen
  times for them.
- Starting up takes longer with many patterns: 1.6 ms with two, 2.2 ms
  with 16 and 9 ms with 256.
- The size limit of a regex applies to each pattern, and again to all of
  them together for the joined regex and the set. Patterns that fit only
  one by one are searched for one by one, which is slow and nothing says
  so.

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

### Whole words with `-w`

With `-w` (`--word-regexp`) a match counts only where it is a whole word:
where no word character comes right before it, and none right after it.
This is grep's rule, and the flag and its long name are grep's.

```
minigrep -w fish a.txt
```

`fish` is found in `one fish`, `(fish)` and `fish, fowl`, and not in
`catfish`, `fishing`, `fish_tank` or `fish2`.

- A word character is a letter, a digit or an underscore, of any script,
  as `\w` is. `-w caf` does not match `café`.
- The pattern need not be a word. `-w 'red fish'` and `-w 'fo+'` are held
  to the same rule, which looks only at what is on either side of the
  match.
- The rule is about the characters outside the match, whatever the match
  starts and ends with. `-w @home` matches in `at @home` and not in
  `me@home`, where the `e` is right before it. `\b@home\b` has that the
  other way round.
- A line matches if any match on it is a whole word. `-w foo` matches
  `foobar foo` by the second `foo`, and `-w 'foo|foobar'` matches `foobar`
  by the second branch.
- An empty match is a whole word where it has no word character on either
  side: on an empty line, at an end of a line next to something that is
  not a word character, and between two such characters. So `-w ''`
  selects `a, b` and not `a b`.
- With several patterns, each is held to the rule on its own.
- With `-x`, `-w` adds nothing. See "Whole lines with `-x`".
- `-F`, `-i`, `-v`, `-c`, `-l`, `-q`, `-m` and the context flags work as
  they do without it. With `-F` the text is plain and still has to stand
  as a whole word. `-o` prints the whole words and colours mark them, and
  not the same text inside a longer word.
- `^`, `$`, `\b` and the flags in a pattern mean what they mean without
  `-w`. A pattern that cannot be built is reported in the same words, with
  the same place.
- A byte that is not valid UTF-8 is no word character: `-w caf` matches
  the line `caf\xe9`, which is `café` in Latin-1. grep in a UTF-8 locale
  does the same.

The pattern is put between two things of minigrep's own before it goes to
the `regex` crate, in a group so that its `|` and its flags stay inside:

```
(?:\b{start-half}|\b{start})(?:PATTERN)(?:\b{end-half}|\b{end})
```

`\b{start-half}` holds where no word character comes before, and
`\b{end-half}` where none comes after. Each looks at one side only. They
hold nowhere next to a byte that is not valid UTF-8, which is what
`\b{start}` and `\b{end}`, the start and the end of a word, are there
for: they do.

Where this differs from grep:

- Of the parts `-o` prints, grep misses some. With `a*.` on the line
  `a-.a-b` minigrep prints `a-`, `a` and `b`, and grep 3.11 prints `a-`
  and `b`, though the second `a` has `.` before it and `-` after it. That
  was so for 2 to 5 in 400 patterns made at random.
- With several patterns or branches, grep can pass by an empty match that
  is a whole word. `-w 'b*|\.a'` selects the line `.ab` here, by the empty
  match at its start, and not in grep, which selects it for `-w 'b*'`.
- Next to a byte that is not valid UTF-8, a match that itself starts or
  ends with something that is not a word character is not found:
  `-w @home` does not match the line `\xff@home`, and grep does. This is
  open in `FEATURES.md`.
- In the C locale grep takes only ASCII letters as word characters, so
  `grep -w caf` matches `café` there. minigrep has no locale.

The lines selected were the same as with `grep -E -w` for 50 patterns on a
file of 34 lines chosen for this, and for 2,196 of 2,200 searches made at
random from a few pieces, with one to three patterns, `-i`, `-v`, `^` and
`$`, on lines of ASCII and of `é`. The four that differed had a pattern
that can match nothing, and were of the second kind above.

Reasons:

- It is what grep does, and the lines selected are grep's.
- The rule is inside the regex and not checked after a match is found.
  The `regex` crate then looks for another match where the first one is
  no whole word, at the same place or further on, which a check afterwards
  would have to do by hand. grep checks afterwards, and that is where it
  misses parts.
- `\b` on both sides is not the rule: it wants a word character next to
  it, inside the match. For a pattern that starts and ends with word
  characters the two are the same, and for `@home` or `foo ` they are not.
- Letters of any script are word characters because `\w` and `\b` follow
  Unicode in a pattern, and a word should not be two things.
- A search of blocks, `-o`, colours and several patterns need no code of
  their own, because the search only ever sees a regex. It is the reason
  `-F` is built the same way.

Consequences:

- "A pattern is handed to the `regex` crate as it was typed" has an
  exception here. `-x` is the other.
- A pattern that ends in a comment, as `(?x) foo # a word` does, would
  take the `)` of its group into the comment. The regex is then built
  with a newline before the `)`, which ends the comment and stands for
  nothing where there can be one.
- The two ends are kin of `\b`, and are searched for many times slower in
  text with bytes outside ASCII. So with `-w` a block ends before the first
  line with such a byte, as it does for `\b`. See "Passing over lines in
  blocks".
- The text of a pattern with `^` or `$`, and whether it is searched for in
  blocks at all, are read off the pattern as it was typed.
- `-w` costs about what writing `\b` on both sides costs. With `-c` on a
  file of 30 MB with lines of 65 bytes, in seconds, best of 15. "Four
  patterns" are `the`, `were`, `been` and `matcher`, each with its own
  `-e`. The last row is the same file with a character outside ASCII on
  one line in ten:

  | Pattern | Lines selected with `-w` | Without `-w` | `-w` | grep 3.11 `-w` |
  |---|---|---|---|---|
  | `zzzz` | 0 | 0.010 | 0.011 | 0.008 |
  | `matcher` | 93 | 0.011 | 0.011 | 0.029 |
  | `the` | 40,219 | 0.043 | 0.059 | 0.235 |
  | `were\|been` | 77,243 | 0.042 | 0.051 | 0.125 |
  | `[a-z]+ing` | 39,992 | 0.084 | 0.091 | 0.183 |
  | Four patterns | 111,025 | 0.051 | 0.080 | 0.141 |
  | `the`, not all ASCII | 40,219 | 0.047 | 0.068 | 0.238 |

  `the` is on 266,141 lines without `-w`, as part of `they`, `other` and
  the like, so more lines are read and turned down with it than are
  selected. `\bthe\b` took 0.061 s.

### Whole lines with `-x`

With `-x` (`--line-regexp`) a line is selected only when the pattern matches
all of it, from its first character to its last. This is grep's rule, and
the flag and its long name are grep's.

```
minigrep -x fish a.txt
```

`fish` selects the line `fish`, and not `one fish`, `fish ` or `fishing`.

- The pattern is taken as a whole. `-x 'red|fish'` selects the lines `red`
  and `fish`, and not `redfish`.
- Any way the pattern can match will do: `-x 'a|ab'` selects `ab`.
- The empty pattern selects the lines with nothing in them. A pattern that
  can match nothing, such as `a*`, selects them too.
- A `\r` before the `\n` is part of the line, as it is for `$`: `-x fish`
  does not select `fish\r`. See "Lines that end in `\r\n`".
- With several patterns, a line is selected when any one of them matches
  all of it.
- `-F`, `-i`, `-v`, `-c`, `-l`, `-q`, `-m` and the context flags work as
  they do without it. With `-F` the line has to be the text and nothing
  more. `-o` prints the line, since the match is all of it, and colours
  mark all of it.
- `-w` adds nothing to `-x`, in either order: the whole line has nothing
  on either side of it. This is grep's rule too.
- `^`, `$`, `\b` and the flags in a pattern mean what they mean without
  `-x`. A pattern that cannot be built is reported in the same words, with
  the same place.

The pattern is put between `^` and `$` before it goes to the `regex` crate,
in a group so that its `|` and its flags stay inside:

```
^(?:PATTERN)$
```

Against `grep -x`, with `-E` and with `-F`, the lines selected were the same
for 39 patterns on a file of 19 lines chosen for this, and for 600 searches
made at random with one to three patterns, `-i`, `-v` and `-w`, on 20,000
lines of ASCII and of `é`. So were the parts `-o` prints, which were
compared in the searches without `-v`. One thing differed: with `-x`, `-w`
and `-o` together grep 3.11 prints an empty line after the parts, and
minigrep does not.

Reasons:

- It is what grep does.
- It is built as `-w` is, for the same reason: everything after the
  matcher sees a regex, and needs no code for the flag.
- `^` and `$` are what the search of blocks already knows how to treat.

Consequences:

- It is the second place, after `-w`, where a pattern is not handed to the
  `regex` crate as it was typed.
- A pattern that ends in a comment gets a newline before the `)`, as with
  `-w`.
- For the search of blocks a pattern with `-x` is a pattern with `^` and
  `$`. A block is searched for it where it has text of three characters
  that every match holds, and its lines are read where it has none, as for
  `-x ''` and `-x 'red|fish'`. Plain text with `-x` is read for its text in
  the same way. See "Patterns with `^` or `$`".
- `-x` costs what writing `^(...)$` costs. With `-c` on a file of 30 MB,
  in seconds, best of 15. A seventh of its 551,189 lines are empty, one in
  fifty is `the end` and nothing more, and 111 are `matcher`. "Three
  patterns" are `matcher`, `the end` and `zzz`, each with its own `-e`:

  | Pattern | Lines selected with `-x` | Without `-x` | `-x` | grep 3.11 `-x` |
  |---|---|---|---|---|
  | `zzzz` | 0 | 0.009 | 0.010 | 0.024 |
  | `matcher` | 111 | 0.010 | 0.011 | 0.025 |
  | `the end` | 11,024 | 0.012 | 0.015 | 0.026 |
  | `the end` with `-F` | 11,024 | 0.012 | 0.014 | 0.022 |
  | `the .*` | 14,201 | 0.043 | 0.036 | 0.060 |
  | `.*end` | 11,024 | 0.069 | 0.070 | 0.034 |
  | The empty pattern | 77,150 | 0.038 | 0.030 | 0.030 |
  | `[a-z ]+` | 474,039 | 0.039 | 0.086 | 1.436 |
  | Three patterns | 11,135 | 0.026 | 0.034 | 0.026 |

  Each took the same with `^(...)$` written by hand, within what two runs
  differ by. `.*end` takes what it takes without `-x`, which is twice what
  grep takes with it.

## Passing over lines in blocks

Where few lines match, most of the input is lines that are neither selected
nor printed. They are not read one by one. The search looks through the
whole lines in the read buffer in one go, passes over the ones that cannot
match, and reads only the line after them, which is matched as any line is.
What is printed, and the exit code, are the same as when every line is read.

How the search does it, in `search.rs`:

- A block is the read buffer up to its last `\n`. The matcher says how many
  lines at the start of it do not match. Those are the clear lines.
- The clear lines are consumed from the buffer without being split. Their
  `\n` are counted for the line numbers, and they are looked through for a
  NUL, which makes the input binary from there as it does in a line that is
  read.
- With `-B` or `-C`, the last lines before the one that may match are not
  passed over. They are read, so that they are held if that line is
  selected.
- The line after the clear lines is read and matched the old way. Whether
  it is selected is settled there, not in the block.
- Lines are read one by one, as before, while lines are printed after a
  selected line, with `-v`, and for a line that is longer than the buffer.
- A block costs a search. Where it passes over fewer than four lines, the
  search waits before the next block, and twice as long each time that
  happens again. A block that passes over more halves the wait. So where
  line after line matches, nearly every line is read as before and blocks
  are tried only now and then.
- A block is not searched at all where the matcher says that a search of
  it would take longer than reading its lines. Then 16 lines are read one
  by one, and twice as many after each such block in a row. See "Patterns
  with `^` or `$`" below.

How the matcher does it, in `matcher.rs`:

- All the patterns are joined into one regex, as `(?:a)|(?:b)`, built with
  the same flags. It is used only to find where a line may match, never to
  say that one does.
- A line is matched without what is around it. In a block it has a `\n` on
  either side. That makes no difference to anything in a regex but an
  anchor: a `\n` is not a word character, so `\b` holds in the same places.
  For `^` and `$` the regex for blocks is built with `multi_line`, which
  makes them the start and the end of each line.
- So where a pattern matches a line, the regex for blocks matches at the
  same place in the block. It can match in other places too, such as from
  the end of one line into the next with `a\s+b`. A line that is only
  wrongly suspected is read and turned down, which costs time and nothing
  else.
- Where no match can have a `\n` in it, `find` gives the leftmost match
  in the block. No match starts before it, so the lines before the line it
  starts on are clear. That is one search of those lines.
- Where a match can have a `\n` in it, as with `a\s+b` or `foo[^,]*`,
  `shortest_match` finds where the first match ends, and stops there. The
  lines before the line it ends on are clear if the regex has no match in
  them, which is asked next, with `shortest_match` again. The regex crate
  does not promise that `shortest_match` reports the match that ends
  first: for `a\nb\na|b` it reports the long one, which ends two lines
  after a line that matches. In that case `find` gives the leftmost match
  in those lines.
- What can match a `\n` is told from the characters of the patterns: an
  escape other than `\d`, `\w`, the word boundaries and an escaped
  punctuation character, a class that starts with `[^`, a class by name
  such as `[[:space:]]`, the flag `s`, and a control character, which a
  range in a class could start at. Plain text with `-F` has none of these.
  Both ways give lines that are clear, so a pattern that is taken for the
  wrong kind is searched correctly and more slowly.

Some patterns are not searched for in blocks, and every line is read for
them as before:

- A pattern with `\A` or `\z`, which are the ends of the input whatever the
  flags are.
- A pattern with `^` or `$` and a group that may set the flag `m` or `R`
  itself, as in `(?-m)^foo`. With `-m` the anchors stay the ends of the
  input, and with `R` a `$` no longer matches between `\r` and `\n`.
- A pattern with `^` or `$` and no text that every match has to hold, as in
  `^$`, `^\s*$` and `^[0-9]+`. This one is for speed and not for the
  result. See the reasons.
- Patterns that cannot be joined: two that name a group the same, or one
  that ends in a `(?x)` comment, which takes in the `)` of its group.
- One such pattern among several keeps all of them out of blocks.

The matcher goes by the characters of a pattern for this and does not parse
it. It errs on the side of reading every line: a `^` in a class counts as an
anchor, and any group that could be setting `m` or `R` counts as doing it.

### Patterns with `^` or `$`

Against one line, the regex crate turns such a pattern down at the first
byte of the line or at the last, whatever the line holds. In a block it
looks for text of the pattern and then into each place it finds it. Where
that text is rare a block is many times faster than its lines, and where it
is frequent it is slower. So for these patterns the matcher looks at the
block before it is searched:

- The text of a pattern is three characters or more in a row that stand
  for themselves and that every match has to hold, as before. It is the
  text the pattern starts with, after a `^` or not. If it does not start
  with text, it is the longest text before the first `.*` or `.+`, or the
  longest there is if none comes before.
- A pattern that is nothing but text with `^` before it or `$` after it,
  as `^foo` and `foo$`, is always searched for in blocks.
- For any other pattern with `^` or `$`, the first 1,024 bytes of the
  block are looked through for its text. If the text is there more than
  once for every eight lines, the block is not searched, and the search
  reads lines as set out above.
- With several patterns, the texts of all the patterns of that kind are
  counted together.
- A pattern with `^` or `$` and no text is not searched for in blocks at
  all, as before.

Timings with `-c` on a file of 30 MB with lines of 70 bytes, in seconds,
best of 21. "Lines" is the same search with blocks turned off, by a switch
that was in the source for these timings only:

| Pattern | Text is on | Before | After | Lines | grep 3.11 |
|---|---|---|---|---|---|
| `^[a-z]+ the` | 38% of the lines | 0.324 | 0.049 | 0.053 | 0.78 |
| `[a-z]+ the$` | 38% | 0.711 | 0.038 | 0.039 | 0.21 |
| `^[a-z]+ th.*ing$` | 50% | 0.109 | 0.052 | 0.053 | 0.12 |
| `^.*the$` | 45% | 0.123 | 0.096 | 0.093 | 0.11 |
| `^the` | 45% | 0.046 | 0.035 | 0.043 | 0.048 |
| `the$` | 45% | 0.040 | 0.031 | 0.038 | 0.030 |
| `^[a-z]+ matcher` | 3% | 0.023 | 0.016 | 0.050 | 0.097 |
| `^SIGPIPE` | 75 lines | 0.013 | 0.011 | 0.043 | 0.011 |

Of 36 patterns with `^` or `$` that were timed this way, none took more
than 1.07 times what its lines take, which is what two runs differ by. On
lines of 320 bytes the most was 1.08 times, for `the$`.

Reasons:

- Most of the 0.324 s was one call. The lines before a match were asked
  about with `is_match`, which for a regex of this kind took 10 to 18
  times as long as `shortest_match` or `find` over the same lines, when
  they held no match: 0.45 s against 0.045 s for `^[a-z]+ the`, and 1.03 s
  against 0.056 s for `[a-z]+ the$`. It is no longer called on a block.
- With that gone a block still took 0.060 s for `^[a-z]+ the` against
  0.049 s for its lines, and 0.072 s against 0.038 s for `[a-z]+ the$`.
  The rest is the places where the text is found: the regex crate goes
  back and forth from each to see whether a match is there.
- One place in eight lines is where `[a-z]+ text$` took the same time
  either way. With the text on 11% of the lines a block took 0.033 s and
  the lines 0.035 s, and on 16% it was 0.049 s against 0.036 s. For
  `^[a-z]+ text` the two were equal at one line in four. The lower mark is
  used for both, so that neither is slower.
- A look at 1,024 bytes costs 0.2 to 0.5 microseconds, and tells of 14
  lines of 70 bytes. Reading 16 lines costs about 1.6 microseconds, so
  that many are read at the least after a block that is not searched. The
  doubling makes the look next to nothing where the text is frequent all
  through.
- The wait after a block that is not searched is kept apart from the wait
  after a block that passes over too little. With one wait for both, a
  file where the text was on one line in nine was read line by line from
  early on to its end, at twice the time blocks take there.
- A pattern that starts with text and goes on, as `^the.*foo`, was at
  first always searched for in blocks, like `^the`. On lines of 320 bytes
  that took 1.7 times as long as the lines, and `^the$` 2.2 times.
- The regex crate was measured to go by the text before a `.*`: for
  `^[a-z]+ the.*SIGPIPE` a block took 0.075 s against 0.046 s for the
  lines, though `SIGPIPE` is on 75 lines. With `^[a-z]+ zzz.*SIGPIPE` it
  took 0.013 s.
- `find` in place of `shortest_match` is one search where it was two. It
  is kept to patterns whose matches stay on a line: for `foo[^,]*` it
  follows a match to the next comma, across lines, and back.
- Reading the lines inside the block, without the block search, was tried
  for these patterns and took what reading them the old way takes.

Consequences:

- A pattern of this kind takes about what its lines take where its text
  is frequent, and is as fast as before where it is rare.
- In between, with the text on one line in ten or so, some blocks are
  searched and some are not, and the time is in between too: 0.033 s for
  `^[a-z]+ pattern`, against 0.028 s with every block searched and
  0.049 s with none.
- For `^[a-z]+ text` with the text on one line in four to eight, blocks
  would be 1.2 to 1.6 times faster and are not used.
- Which text the regex crate goes by is not known, only measured for the
  shapes above. For a pattern of another shape the matcher can count the
  wrong text, and a block can again take longer than its lines.
- `^fo` and `^f.o` have no text of three characters and are read line by
  line. In blocks `^of` took 0.018 s against 0.038 s.

Timings, on a file of 30 MB with warm caches, in seconds, best of 9. Short
lines are about 8 bytes and ordinary lines about 70.

| Search | Lines | Before | After | grep 3.11 |
|---|---|---|---|---|
| No line matches | short | 0.219 | 0.012 | 0.013 |
| About 100 lines match | short | 0.214 | 0.011 | 0.012 |
| 0.3% of the lines match | short | 0.212 | 0.019 | 0.033 |
| 7% of the lines match | short | 0.254 | 0.088 | 0.082 |
| Every line matches | short | 0.477 | 0.463 | 0.351 |
| No line matches | ordinary | 0.047 | 0.012 | 0.013 |
| About 100 lines match | ordinary | 0.046 | 0.014 | 0.012 |
| 2% of the lines match | ordinary | 0.051 | 0.020 | 0.034 |
| 43% of the lines match | ordinary | 0.071 | 0.076 | 0.087 |
| Every line matches | ordinary | 0.082 | 0.090 | 0.078 |

The last two rows of each kind are within what two runs of the same binary
differ by, which was up to a tenth.

Reasons:

- The cost was per line: about 55 ns for each line read, whatever was on
  it. On short lines that came to 19 times the time grep takes when nothing
  matches. A search of the buffer as one text costs per byte, at the speed
  the regex crate searches for a literal.
- The lines that may match are still matched line by line, so everything
  that is said about a line elsewhere in this file holds unchanged: what
  `^` and `$` are, the `\r`, bytes that are not UTF-8, the parts for `-o`.
  Only finding the lines that need no look is new.
- A wrong result would be a line that is passed over though it matches,
  which shows nowhere. So the regex for blocks is only trusted to say where
  nothing matches, and a pattern is kept out of blocks whenever its
  characters leave room for doubt.
- Joining patterns was turned down for matching lines, in "Several
  patterns", because a comment or a group name can reach into the next
  pattern. Both make the joined regex fail to build, and then there is
  none. One regex for all patterns is one search of the block. With a
  regex for each, a block that one pattern matches often was searched again
  and again for the others.
- `find` alone would do in place of `shortest_match` for every pattern. It
  follows a match to its end and back to its start, and for a pattern like
  `foo[^,]*` that is every byte to the next comma, across lines, both
  ways. That was measured at twice the time of reading every line. So it
  is used only where a match stays on one line.
- A regex with `\b`, `\B`, `\<` or `\>` is searched for many times slower
  once the text has a byte outside ASCII: `\b\d+\b` took 9 times as long on
  a block as on its lines, in text where one line in twenty had a character
  outside ASCII. So for such a regex a block ends before the first line
  with such a byte, and that line is read. The ends of a whole word that
  `-w` asks for are of the same kind, and a block ends there with `-w`
  too.
- Against one line, the regex crate turns a pattern like `^[0-9]+` or
  `\s+$` down at the first byte of the line, or at the last. In a block
  every line start is a place to try and there is no text to look for
  first, so every byte is gone through: `^$` took twice as long on ordinary
  lines, and `^[A-Z]` 2.3 times. With text to look for that is rare, as in
  `^foo` and `^\s*foo`, a block is 4 times faster than its lines. Three
  characters in a row that stand for themselves count as such text.
- The wait before the next block keeps a search where many lines match at
  the speed it had. When a block that passed over a single line still
  counted as worth it, `a` took 1.4 times as long as before on short lines,
  where it is on four lines in ten, and `a[^,]*` 1.7 times.

Consequences:

- What is printed does not depend on any of this. The same tests pass with
  blocks and without, and one unit test runs each search both ways.
- The read buffer and the first chunk are as they were: 8 KiB. A block is
  never more than that.
- A search where most lines match gains nothing, and neither does `-v`.
  Reading a line still costs what it did.
- A pattern with an anchor and no text is as slow as it was. On short
  lines `^$` takes twice the time grep takes, and `^[0-9]+` 3.5 times.
  With `find`, a block for `^[0-9]+` took half the time of its lines on
  ordinary lines, and for `^$` 2.6 times as long.
- A pattern that the matcher keeps out of blocks is searched correctly and
  slowly. Nothing says so.
- A regex with `\b` gains less in text with many characters outside ASCII,
  and nothing where every line has one. So does every search with `-w`.
- With several patterns a block is searched once for all of them, and so
  is a line that is read.
- `find`, `shortest_match`, `multi_line` and the rules for `^`, `$`, `\A`,
  `\z`, `\b` and the flags `m` and `R` are things of the `regex` crate
  that the search now counts on. A table of patterns in `matcher.rs` holds each of
  them to the result of matching line by line.

## Searching on several threads

With `-r`, the files found under a folder are searched on several threads.
The output is what it is on one thread, byte for byte and in the same order:
the lines of each file where the file has its place, and after them what is
said about the file on stderr.

- One thread walks the folders, hands out the files and writes the output.
  It is the thread the run started on. The others only search.
- There is a searching thread for each core but one. With one core there
  is none, and the files are searched in turn as before. The number
  follows the cores the process may run on, so `taskset -c 0 minigrep -r
  ...` searches on one thread.
- `-j NUM` (`--threads`) sets the number: NUM threads in all, with the
  first one counted, so NUM - 1 that search. `-j 1` is one thread: the
  files are searched in turn and no thread is started. See "The number of
  threads" below.
- A searching thread prints the lines of a file into memory. When the turn
  of the file comes, the first thread writes them out, and then reports
  what there is to report: `binary file matches`, or why the file could not
  be read.
- No more than 1 MiB of output is held for one file. A file that prints
  more is searched again when its turn has come, by the first thread and
  straight to the output, as every file was before.
- Files go to the searching threads 16 at a time. For each of those threads
  two such batches can be waiting for their turn, searched or not, and one
  more batch is being put together. So the walk runs at most that far ahead
  of the output: 112 files on four cores.
- A file that is named on the command line, and standard input, are
  searched by the first thread when their turn comes, straight to the
  output. So is every file without `-r`.
- With `-q`, and when the output pipe is closed, the run ends as before.
  The searching threads stop after the file they are on, and what they
  found in files past that point is dropped without a word.

`threads.rs` does the handing out and the putting back in order, and knows
nothing of files. `main.rs` says which inputs are for the other threads and
what is done with one. `printer.rs` makes the printers that write into
memory, and writes what they held.

Timings, on a tree of 6,000 text files of 3 KB on average, given five
times over so that 30,000 files are searched, with warm caches on four
cores, in seconds, best of 15:

| Search | One thread | Threads | grep -r |
|---|---|---|---|
| No line matches | 0.190 | 0.078 | 0.146 |
| 375 lines match | 0.178 | 0.076 | 0.139 |
| 46,665 lines match | 0.222 | 0.110 | 0.227 |
| 607,380 lines match | 0.441 | 0.216 | 0.426 |

The times of one run to the next differ by a fifth.

Reasons:

- The order of the output is part of what minigrep prints, as set out in
  "Order", and so is where a message stands among the lines. Holding the
  output of a file until its turn keeps both, whatever order the files are
  finished in.
- The walk stays on one thread because it gives the order. `ignore` has a
  walker for several threads, and it hands out the files in no order.
- A file that is named stays with the first thread so that its lines are
  written as they are found. It is the one place where a single huge file
  is likely, and holding its output would cost memory for nothing: it has
  no file after it to wait for.
- The limit of 1 MiB keeps the memory bounded whatever the files hold: at
  most 32 MiB for each searching thread, and that only if every file
  waiting prints nearly 1 MiB. Without a limit, a folder of logs where most
  lines match would be held in memory whole. Searching such a file a second
  time costs at most the search of its first 1 MiB of output, and after it
  the file is written as fast as it was before.
- Handing a thread one file at a time was no faster than one thread
  alone, and up to twice as slow: 0.040 to 0.091 s for the 6,000 files
  against 0.039 s. Waking a thread costs more than searching a file of
  3 KB. In batches of 16 the same search takes 0.017 s. Batches of 32 or 64
  were no faster by more than the runs differ, and hold twice or four times
  the output.
- A searching thread for every core was no faster than one fewer, and
  slower in most runs: the first thread has the walk to do, which is as
  much work as a searching thread has when the files are small.
- Each searching thread has its own copy of the matcher. The regex crate
  keeps the memory a search needs with the regex, and hands it out fastest
  to the thread that used it first.
- The threads come from the standard library: scoped threads and channels.
  `rayon` and `crossbeam` are not in `Cargo.toml`.
- A panic on a searching thread ends the run with that panic. Without care
  the first thread would wait for ever for the files that thread had.

Consequences:

- The walk is now what takes the time. Of the 0.039 s that one thread
  takes for the 6,000 files, 0.013 s is the walk, and it is on one thread.
  With four cores the search is 2.4 times as fast, not 4. `find` walks the
  same tree in 0.007 s.
- Files are opened and read before their turn, and folders are read ahead
  of the file being written. With `-q` a file after the first selected line
  can have been read. Nothing is printed or reported of it, and under a
  folder only regular files are read, so it cannot block.
- Memory use goes up with the output that waits for its turn. A search of
  that tree that prints every line peaked at 6.5 MB, against 4.4 MB on one
  thread.
- Without `-r`, and for files that are named, nothing changes: one thread.
- On a Windows console that takes colours only by calls and not by escapes
  in the output, the files are searched on one thread, since the output of
  a file cannot be held as bytes.
- If the system lets no thread be started, the files are searched on one
  thread. If it lets fewer be started, those are used.
- The message of a file that cannot be read, and of a binary file that
  matches, is still written after the lines of the files before it, with
  the output flushed first.

### The number of threads

- `-j NUM`, `-jNUM`, `--threads NUM` and `--threads=NUM` are the same.
- NUM counts every thread of the run. Without the flag it is the number of
  cores, so `-j 4` on four cores is the default.
- A NUM of 0 leaves the number to the machine, as without the flag. The
  last `-j` counts, so `-j 0` takes back one given earlier, such as in an
  alias.
- A NUM above the number of cores is taken as it is. A NUM above 256, or
  too big to hold, stands for 256.
- Anything that is not a whole number of 0 or more is wrong usage, with
  exit code 2:
  `minigrep: invalid value 'x' for '--threads <NUM>': not a number of threads; try 'minigrep --help'`.
  `-j=2` is that too: a `=` right after a short option is part of its
  value. `--threads=2` is two threads.
- The output, the messages and the exit code are the same for every NUM.
- Without `-r`, and for files that are named, `-j` changes nothing.

Reasons:

- `-j` and `--threads` are ripgrep's names, and `-j` is what `make` has.
  grep has no such flag, and uses neither name for anything else.
- NUM counts the first thread so that `-j 1` says what it does: one
  thread. Counting only the threads that search would make that `-j 0`.
- A NUM of 0 is the default in ripgrep too.
- The bound of 256 is there because each searching thread has a matcher of
  its own and can hold up to 32 MiB of output. More threads than cores can
  help where reading a file is slow, as on a network disk, so the bound is
  not the number of cores.
- A NUM above the bound is not an error, as a NUM too big for `-m` and
  `-C` is not one.

Consequences:

- `-j 1` takes the time that `taskset -c 0` took before there was a flag.
  For the tree of the timings above, on four cores, in seconds, best of
  25:

  | Search | `-j 1` | `-j 2` | `-j 3` | `-j 4` | `-j 8` |
  |---|---|---|---|---|---|
  | No line matches | 0.179 | 0.145 | 0.077 | 0.060 | 0.093 |
  | 375 lines match | 0.177 | 0.168 | 0.077 | 0.069 | 0.096 |
  | 46,665 lines match | 0.212 | 0.205 | 0.107 | 0.102 | 0.099 |
  | 607,380 lines match | 0.459 | 0.397 | 0.242 | 0.209 | 0.212 |

- `-j 2` gains little over `-j 1`: it takes 0.8 to 1.0 times as long. Its
  one searching thread does the work, and the first thread mostly waits
  for it.
- More threads than cores gain nothing on a disk that is in the cache.
  Where no line matches, `-j 8` took 1.5 times as long as `-j 4` here and
  1.3 times in a later timing. That is open in `FEATURES.md`.

## Layout

One binary crate with seven flat modules. There is no lib crate.

| File | Holds | Crate it owns |
|---|---|---|
| `src/main.rs` | `main() -> ExitCode`: parse arguments, call `run()`, print errors. `run()` opens and searches the inputs, each in its turn or ahead of it on another thread, works out the exit code and treats a broken pipe as a quiet exit. Kept thin. | `anyhow` |
| `src/cli.rs` | The clap `Args` struct, and turning it into plain option structs. | `clap` |
| `src/walk.rs` | The one function that turns the paths on the command line into a sorted stream of inputs to search: standard input, a file that was named or found under a folder, a folder that could not be read, or a warning about a line of an ignore file. It decides what `-`, a folder and no path at all stand for, which files under a folder are left out, and says when a folder is all that is searched, which turns the file-name prefix on. It is built once, from options that can hold a glob with a mistake in it. | `ignore` |
| `src/matcher.rs` | Building the `Matcher` from the pattern argument and flags: one `regex::bytes::Regex` for each pattern, and for several patterns a joined regex and a `RegexSet` that search a line or a block of lines for all of them at once. Telling whether a line matches, which parts of it do, and which lines at the start of a block do not. | `regex` |
| `src/search.rs` | All line handling: reading bytes, splitting lines, passing over lines in blocks, stripping the line terminator, binary detection, invert, count, context, asking for the parts of a line, the limit on selected lines. | none |
| `src/printer.rs` | Output: `path:line:text`, the parts of a line each on a line of its own, the `--` between groups, headings, colour and when to use it, writing bytes. Printing the lines of a file into memory, and writing them out later. | `termcolor` |
| `src/threads.rs` | Working on items on several threads and handing back what came of each in the order of the items. It knows nothing of files or searching. | none |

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
- `walk.rs` opens no file and reads a folder only when it is asked for the
  next input, so `-q` can stop the walk. `main.rs` opens the files it is
  handed.
- Only `main.rs` and `threads.rs` know that there are threads. A searching
  thread calls `search.rs` with a printer of its own, and nothing in
  `search.rs`, `matcher.rs` or `printer.rs` is shared between two threads
  while it is being changed.
- Six module files exist from the start, and a module stays empty until the
  stage that needs it. `threads.rs` came with the speed stage.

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
- **Handing work to threads and keeping the order.** `threads.rs`, on scoped
  threads and channels from the standard library. See "Searching on several
  threads".
- **Counting newlines and looking for a NUL in a block.** Both go through
  the bytes in short pieces, in a form the compiler turns into steps of many
  bytes. Counting with `filter().count()` and looking with `contains()` took
  more time than the search of the block itself.

## Testing

### Unit tests, inside the modules

Unit tests never touch the disk and never start a process.

- `search.rs` has the most: last line without a newline, CRLF, empty file,
  line numbers, invert, count, binary detection, invalid bytes passing
  through, the context cases (overlapping windows, adjacent matches, start
  and end of file, the `--` separator), `-o` alone, with invert and with
  context, and `-m`: where reading stops, the count, invert, and the lines
  after the last selected line. Input is in-memory bytes. For lines passed
  over in blocks: one test runs a table of patterns, options, inputs and
  buffer sizes with blocks and without and holds the two to the same
  output, and others cover line numbers, the lines before a selected line,
  a NUL in a line that is passed over, the end of the input, and when the
  next block is tried.
- `printer.rs`: with and without file name and line numbers, context lines,
  where the `--` comes within a file and between files, the parts of a line
  and a line with none, several matches on one line.
  `termcolor::NoColor<Vec<u8>>` gives plain output and
  `termcolor::Ansi<Vec<u8>>` gives the exact escape bytes. Output that is
  held in memory is held to what the same lines give when they are printed
  in their place, with colours and without.
- `matcher.rs`: a table of flag-to-behaviour cases, a table of cases for each
  part of the pattern syntax, what matches on a line that is not valid UTF-8,
  invalid patterns returning their place and reason, several patterns in
  one argument, and plain text with `-F`: each special character taken as
  itself, with `-i`, and with bytes that are not valid UTF-8. Whole words
  with `-w`: a table of what is a whole word and what is not, with every
  kind of character on either side, with the other flags, with several
  patterns each way they are looked for, the parts of a line, a pattern
  that ends in a comment, and an invalid pattern. Whole lines with `-x`:
  the same tables, and that `-w` adds nothing. The parts of a
  line: left to right, none empty or overlapping, anchors, and which part
  comes next with several patterns. For several patterns: which lists are
  joined and which have a set, and for 21 lists of patterns that the
  joined regex and the set say of each line what the patterns say one by
  one. For blocks: a table of patterns, with
  every kind of anchor, flag, word boundary and match across lines, where
  no line that matches may be among the lines called clear, and tables of
  which patterns are searched for in blocks at all, of the text of a
  pattern with `^` or `$`, of how frequent a text has to be for a block
  not to be searched, and of which patterns can match a `\n`. The same
  for whole words: no line that matches among the lines called clear,
  and where a block is cut off. And for whole lines, with which patterns
  are searched for in blocks.
- `cli.rs`: clap's `debug_assert()` on the argument definition, and a few
  `try_parse_from` cases for defaults and conflicting flags, such as `-C`
  with `-A`. For `-NUM`: what the arguments are rewritten to, and which
  digits are left alone. For a `=` right after a short option: the pattern that
  comes of each way to write `-e=`, what the arguments are rewritten to,
  which `=` are left alone, a pattern that is not valid UTF-8, and the
  wrong usage that `-A=1`, `-m=1` and `-j=2` are. For `-j`: each way to
  write it, a NUM of 0, and a NUM above the bound.
- `walk.rs`: tables of cases for the globs: what a glob matches, each part
  of the syntax, the globs that cannot be used, and which files are searched
  when `--include` and `--exclude` come together. What an error of the
  walker is reported as: the error of the operating system for a folder,
  and one warning for each line of an ignore file that cannot be used.
  What is left of a folder that ends in slashes in a row, and that an
  error about that folder names it as it was given. The
  walking itself has no unit tests, since it needs a disk, and is covered
  end to end.
- `threads.rs`: the order of what is handed back, with items that take
  different times, for several numbers of threads and of items. An item
  that is not for a thread keeps its place. How far ahead items are taken,
  that a break ends the run, and that a panic on either side is passed on
  and does not hang. The items are numbers.
- `main.rs` has no unit tests. It is covered end to end.

### End-to-end tests, running the binary

These cover what only a real process can show. Each user-visible behaviour
gets one test; combinations stay in the unit tests.

- Exit codes 0, 1 and 2, including exit 2 when one file fails and the others
  are searched.
- A file many times the size of the read buffer with a few lines that match.
- stdout and stderr separation.
- Stdin, with no path and with `-`.
- Binary files: the message in place of the lines, a NUL on either side of
  the end of the first chunk, and `-c`, `-l` and `-q` left as they are. Under
  a folder: passed over in every mode, reported with `--binary`, and
  reported when named.
- One smoke test per flag, proving it is wired from the command line to the
  output.
- `-w`: a word alone and inside longer words, a pattern that starts or ends
  with something that is not a word character, with each of the other
  flags, the parts `-o` prints, an invalid pattern, and a file many times
  the size of the read buffer with lines outside ASCII in it.
- `-x`: a line that is the pattern and lines that hold it, a pattern with
  branches, the empty pattern, a line that ends in `\r`, with each of the
  other flags and with `-w`, an invalid pattern, and a file many times the
  size of the read buffer.
- One test per part of the pattern syntax, proving the pattern reaches the
  regex the way it was typed.
- Folder search: recursion, hidden files left out and taken in with
  `--hidden`, a hidden path given directly,
  `--include` and `--exclude` alone, repeated and together, a file given
  directly, no path at all, file-name prefixes, slashes in a row at the
  end of a folder, sorted order,
  symlinks named and found, a socket, a folder that cannot be read, and the
  file the output goes to. These tests passed unchanged through the swap
  from `walkdir` to `ignore`, and all but the one on git-ignored files when
  the rules became the default. A tree of 400 files, which is many times what one thread
  is handed at a time: the order of the output in each mode, the `--`
  between files, a file with more output than is held in memory, messages
  on stderr in their place among the lines, and named files and standard
  input between two folders.
- Ignore rules: each kind of line in a `.gitignore` and one further down,
  `.git/info/exclude` and the file for all repositories, `.ignore` files,
  a path given directly and no path at all, a repository inside another,
  hidden files, `--include` and `--exclude`, a run without `-r`, an
  ignored folder that cannot be read, a line that cannot be used, and
  `--no-ignore` with every one of those places in play.
- `-j`: the same output on that tree for eight numbers of threads, how
  many threads there are for each way to write the flag, a run without
  `-r`, and a NUM that is not a number.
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
- Broken pipe: tests that close stdout early, for a file and for a folder,
  written with `std::process` because `assert_cmd` always reads all output.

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
- Each temp dir has an empty `.git` folder, and each command has `HOME` and
  `XDG_CONFIG_HOME` set to a `home` folder in the temp dir, which is there
  only when a test makes it. A folder search goes by ignore rules, and
  without these two the `.gitignore` of this repository and the settings
  of whoever runs the tests would be among them.
- Commands are built with the `cargo_bin_cmd!` macro. `Command::cargo_bin` is
  deprecated in this `assert_cmd` version.

### Not covered by tests

Turning colour on because stdout is a real terminal, and `NO_COLOR` and
`TERM` turning it off again there. There is no pty crate, so tests only see
piped output. Both were checked by hand, with minigrep run on a
pseudo-terminal.

A system that lets no thread be started. Setting that limit takes `libc`.
It was checked by hand, with the limit set from a script: the output was
that of one thread.

How many threads there are is counted only on Linux, where `/proc` has
them, and only if there is a `mkfifo` command to make the pipe the test
needs. Elsewhere the tests of `-j` compare the output and nothing more.

Which threads a test of a folder search without `-j` runs on goes with the
machine. On one core the same tests pass on one thread, which was checked
with `taskset -c 0`.

That a folder search does not go by a `.gitignore` outside a git repository.
The tests run under `target/tmp`, which is inside the repository of minigrep
itself, and the repo rules keep every file inside it, so there is no folder
to try it in. It was not checked by hand either. That the rules of a
repository stop at its top is tested, with one repository inside another.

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

## Not decided yet

- Whether the walk is spread over threads too, and how the order is kept
  then. It is what takes the time in a folder search now. `ignore`'s walker
  for several threads has been an option since the walker swap, and it
  hands out the files in no order.
