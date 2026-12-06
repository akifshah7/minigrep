# minigrep features

Everything planned, grouped into stages that are built in this order. An item
is ticked when it works and its tests pass.

The reasons behind the design are in `DESIGN.md`. Flag names follow grep where
grep has one.

## 1. Core search

- [x] `minigrep PATTERN FILE` prints every line of the file that matches the
      regex pattern
- [x] Lines are printed byte-exact, including lines that are not valid UTF-8
- [x] Lines ending in `\n` or `\r\n`, a last line with no line ending, and
      empty files are all handled
- [x] A `\r` with no `\n` after it is part of the line, also at the very end
      of the file
- [x] Exit code 0 when something matched, 1 when nothing matched, 2 on an error
- [x] Errors go to stderr and name the file
- [x] An invalid pattern is reported on stderr with exit code 2
- [x] The message for an invalid pattern says where the mistake is, counted
      in characters, as in `at character 3`
- [x] When the pattern argument holds several patterns, the message shows
      the one that is wrong and its line, as in `on line 2 at character 3`
- [x] `--help`, and exit code 2 for wrong usage
- [x] A closed output pipe (`minigrep foo file | head`) ends the run quietly,
      with exit code 0
- [x] Every error is a single line. A control character in a file name or
      pattern, such as a newline in a file name, is shown escaped
- [x] Wrong usage is reported in one line that points at `--help`
- [x] A pattern that is not valid UTF-8, or too big to compile, is reported
      like any other invalid pattern
- [x] Output that cannot be written, such as on a full disk, is reported as
      `write error` with exit code 2
- [x] The exit code is still 2 when the error message itself cannot be written
- [x] A flag given more than once is accepted
- [ ] Closed stdout (`minigrep foo file >&-`) is a write error with exit code
      2, as in grep. Today the output is dropped silently, whether lines,
      counts or file names, and the exit code is as if it had been written
- [ ] `--help` exits 2 when its output cannot be written
      (`minigrep --help >/dev/full`), as in grep. Today it exits 0
- [x] An empty file name (`minigrep foo ""`) is reported as a file that does
      not exist, as in grep, and the other files are still searched

## 2. Inputs and output modes

- [x] Several file paths, searched in the order given
- [x] Each line is prefixed with its file name when more than one file is
      searched
- [x] Standard input is searched when no path is given
- [x] `-` as a path means standard input
- [x] Standard input is named `(standard input)` in the file-name prefix, in
      the output of `-l` and in messages, as in grep
- [ ] Closed stdin (`minigrep foo <&-`) is an error with exit code 2, as in
      grep. Today it is searched as empty input and the exit code is 1
- [x] A file that cannot be read is reported on stderr, the other files are
      still searched, and the exit code is 2
- [x] The message for a file that cannot be read is the same in every mode,
      and comes after the output of the files before it
- [x] `-n` prints line numbers
- [x] `-c` prints the number of matching lines per file
- [x] `-c` prints a count of 0 too, and no count for a file that cannot be
      read (grep prints `folder:0` for a folder; minigrep does not)
- [ ] With `-c`, a closed output pipe gives exit code 1 when nothing matched.
      Today the exit code is 0 even when the count that could not be written
      was 0 (`minigrep -c foo file | true`)
- [x] `-l` prints only the names of files that have a match
- [x] `-q` prints nothing and only sets the exit code
- [x] `-l` and `-q` stop reading an input at its first match, and `-q` does
      not open the inputs after it
- [x] `-q` exits 0 on a match even when a file before it could not be read,
      as in grep
- [x] `-q` wins over `-l`, and `-l` over `-c`, in any order

## 3. Patterns

- [x] The pattern syntax set out in `DESIGN.md`: wildcard, repetition,
      anchors, character classes, alternation and groups
- [ ] A misspelt POSIX class is an invalid pattern, as in grep. Today
      `[[:alpah:]]` and `[:alpha:]` are taken as plain classes of the
      characters between the brackets, and match the wrong lines silently
- [x] `-i` ignores case
- [x] `-v` selects the lines that do not match
- [ ] `-v` with nothing but empty patterns (`minigrep -vc '' file`) ends the
      run at once with exit code 1, as in grep: no count is printed and no
      file is opened. Today every file is read, `-c` prints `0` for it, and
      a file that cannot be read is reported with exit code 2
- [ ] `-w` matches whole words only
- [x] `-F` treats the pattern as a fixed string, not a regex
- [x] With `-F`, a pattern that is not valid UTF-8 is searched for as the
      bytes it is
- [ ] `-F` takes text of any length. Today, with `-i`, text of tens of
      thousands of letters outside ASCII is turned down as too big to
      compile
- [x] A newline in the pattern separates several patterns, as in grep. A
      line matching any of them is selected, with and without `-F`
- [x] `-e PATTERN` can be given several times; a line matching any of them is
      selected
- [x] With `-e`, every argument that is not an option is a file
- [x] `-e` takes a pattern that starts with `-`
- [ ] `-e=foo` searches for `=foo`, as in grep. Today the `=` is taken as a
      separator and `foo` is searched for. `-e =foo` does search for `=foo`
- [x] The message for an invalid pattern says which `-e` it is in when there
      are several, as in `in the 2nd -e at character 3`

## 4. Searching folders

- [x] `-r` searches the files under a folder given as a path, to any depth.
      Without `-r` a folder is reported as `Is a directory`, as in grep
- [x] `-r` with no path searches the working directory, as in grep, and the
      paths are printed without `./`
- [x] Hidden files and folders, the ones whose name starts with a dot, are
      left out of a folder search, and a hidden folder is not read
- [x] `--hidden` makes a folder search take hidden files and folders in
- [x] A hidden file or folder named on the command line is searched without
      `--hidden`
- [x] Every other file is searched, including git-ignored files
- [x] `--include GLOB` searches only the files under a folder whose name
      matches, and `--exclude GLOB` leaves out the ones whose name does.
      Both can be given several times and together, and a file that both
      match is left out
- [x] A file named on the command line is searched whatever the globs say
- [x] A glob that cannot be used is reported on stderr with exit code 2
      before any input is read. So are an empty glob and one with a `/`
- [ ] `--exclude-dir GLOB` leaves out the folders whose name matches, as in
      grep. Today a glob is tried on files only, so a folder such as
      `target` cannot be left out by name
- [ ] `?` in a glob matches one character, as in grep. Today it matches one
      byte, so `caf?.txt` does not match `café.txt` and `caf??.txt` does
- [ ] A glob can hold bytes that are not valid UTF-8. Today such a glob is
      turned down as wrong usage
- [x] Files are visited in file-name order within each folder, with the names
      compared as bytes
- [x] File and folder paths can be mixed, and are searched in the order given
- [x] Each line is prefixed with its file path, also when the folder holds
      one file. The path is the folder as it was given with the way down to
      the file added
- [x] A file or folder that cannot be read is reported on stderr, the search
      continues, and the exit code is 2
- [x] Binary files are detected by a NUL byte: one in the first chunk read
      makes the whole file binary, and one in a later line makes it binary
      from that line on
- [x] The lines of a binary file are not printed. If one is selected, stderr
      gets `minigrep: PATH: binary file matches` in their place and the exit
      code is 0, as in grep. `-c`, `-l` and `-q` are not changed by it
- [x] A binary file found under a folder is passed over without a message.
      It is not searched in any mode, and gets no count with `-c`
- [x] `--binary` makes a folder search take binary files in, and report the
      ones that match
- [x] A binary file named on the command line is searched and reported with
      `-r` as without
- [ ] `-a` searches a binary file as text, as in grep. Today the lines of a
      text file with a stray NUL in it cannot be printed
- [ ] A file of bytes that are not text is taken as binary also when it has
      no NUL, such as a short compressed file. Today it is taken as text,
      and a line of it that matches is printed as it is
- [x] A symlink named on the command line is followed. A symlink found under
      a folder is not followed and nothing is printed for it, as in `grep -r`
- [x] A FIFO, socket or device found under a folder is not read
- [x] The file the output is written to is not searched when lines are
      printed. It is reported as `input file is also the output` with exit
      code 2, as in grep (`minigrep -r foo . > found.txt`). Unix only
- [ ] Standard input that is also the output (`minigrep foo < f >> f`) is
      reported in the same way, as in grep. Today it is searched, and the
      lines written to the file are found again until the disk is full

## 5. Context and colour

- [ ] `-A N` prints N lines after each match
- [ ] `-B N` prints N lines before each match
- [ ] `-C N` prints N lines before and after each match
- [ ] Overlapping and adjacent context is printed once, and `--` separates
      groups that are not adjacent
- [ ] Context lines use `-` where matching lines use `:` after the file name
      and line number
- [ ] The matched text is highlighted, and file names and line numbers are
      coloured
- [ ] `--color=auto|always|never`; `auto` colours only when stdout is a
      terminal
- [ ] `NO_COLOR` and `TERM=dumb` turn colour off in `auto`
- [ ] `--heading` prints the file name once above its matches

## 6. Speed

The first item comes first. The others are candidates, kept only if the
measurement shows they help.

- [ ] A repeatable timing run on a large folder tree, compared with `grep -r`
- [ ] Buffer sizes for reading files and writing output
- [ ] Matching against a whole block of the file at once and then finding the
      lines around each match, in place of matching line by line
- [ ] Parallel search across files, with the output order unchanged
- [ ] Searching for several patterns in one pass over a line, in place of
      one pass for each pattern

## 7. Ignore rules and extras

- [ ] The folder walker moves from `walkdir` to `ignore`, with the folder
      tests passing unchanged
- [ ] An opt-in flag to respect `.gitignore`, `.ignore` and git's exclude files
- [ ] File-type filters
- [ ] Truncating very long lines in the output
- [ ] Column number of the first match on a line
