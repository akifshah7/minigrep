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
- [x] A `\r` is part of the line wherever it stands, as in grep: before the
      `\n`, so `name$` does not match `name\r\n`, and with no `\n` after
      it, also at the very end of the file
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
- [ ] `-A=1`, `-B=1`, `-C=1` and `-m=1` are wrong usage with exit code 2, as
      in grep, which takes `=1` as the value. Today the `=` is taken as a
      separator, as it is for `-e=foo`, and the number is 1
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
- [ ] Slashes in a row at the end of a folder are printed as one, as in
      grep: `tree/sub/a.txt` for `tree//` and `./a.txt` for `.//`. Today
      they are all printed, as in `tree//sub/a.txt` and `.//a.txt`. Slashes
      in a row in the middle, as in `tree//sub`, are printed by both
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

- [x] `-A N` prints N lines after each match
- [x] `-B N` prints N lines before each match
- [x] `-C N` prints N lines before and after each match
- [x] Overlapping and adjacent context is printed once, and `--` separates
      groups that are not adjacent
- [x] `--` also separates the groups of two files, as in grep
- [x] Context lines use `-` where matching lines use `:` after the file name
      and line number
- [x] `-A` and `-B` win over `-C`, each for its own side and in any order,
      as in grep
- [x] A context of 0 lines prints `--` wherever lines were left out between
      two matches, as in grep
- [x] With `-v` the context lines are the ones that match, and with `-c`,
      `-l` and `-q` the context flags change nothing
- [x] A context length that is not a whole number is wrong usage, with exit
      code 2. One too big to hold stands for every line, as in grep
- [x] No line of a binary file is printed as context. In a file that turns
      binary after its first chunk, context ends before the first line with
      a NUL
- [x] `-NUM` is short for `-C NUM`, as in grep (`grep -2 fish`), also among
      other short options as in `-2n`. A `-2` that is the value of an
      option, or comes after `--`, is not context
- [x] `-o` prints only the parts of each line that match, each on a line of
      its own with the file name and line number of its line
- [x] The parts are found from left to right, do not overlap and are never
      empty. A line that matches without any text prints nothing
- [x] With several patterns the part that starts first is printed, and of
      the ones that start together the longest, as in grep
- [x] `-o` with `-v` prints nothing, and the exit code goes by the lines
      that do not match, as in grep
- [x] `-o` with `-A`, `-B` or `-C` prints no context line and keeps the `--`
      between groups, as in grep. With `-v` as well, the parts that match of
      the context lines are printed
- [x] `-o` changes nothing with `-c`, `-l` and `-q`
- [x] `-m NUM` stops reading each input after NUM selected lines
- [x] With `-m`, the lines that `-A` asks for after the last selected line
      are still printed, as context lines whatever is on them, as in grep
- [x] With `-m`, `-c` prints no count above NUM, and with `-v` the limit and
      the count go by the lines that do not match
- [x] `-m 0` ends the run at once with exit code 1, as in grep: nothing is
      printed and no input is opened. An invalid pattern is still reported
- [x] A NUM below 0, or too big to hold, is no limit. One that is not a
      whole number is wrong usage, with exit code 2
- [ ] With `-m`, standard input that is a file is left at the line after
      the last selected one, as in grep, so that
      `(minigrep -m 1 fish; cat) < file` prints the rest. Today more has
      been read than was used, and the rest starts further on or is empty
- [ ] With `-o` and with colour, an alternation in one pattern gives the
      longest match, as in grep. Today it gives the first branch that
      matches, so `a|ab` prints or colours `a` of `ab`. `-e a -e ab` gives
      `ab`
- [ ] `--group-separator=SEP` and `--no-group-separator`, as in grep. Today
      `--` is always written between groups when a context flag is given,
      also with `-o`, where nothing else may be printed of a group
- [ ] `-NUM` in an argument that is not valid UTF-8, as in `-2e` with a
      pattern in another encoding right behind it. Today that is wrong
      usage, and `-2 -e PATTERN` has to be written
- [x] The matched text is highlighted, and file names and line numbers are
      coloured
- [x] The `:` and `-` after a file name or line number and the `--` between
      groups are coloured. The colours of every piece are grep's
- [x] `--color=auto|always|never`; `auto` colours only when stdout is a
      terminal
- [x] `auto` is the default, and what `--color` with no value means.
      `--colour` is the same flag
- [x] `NO_COLOR` and `TERM=dumb` turn colour off in `auto`
- [x] On a context line only the prefix is coloured. With `-v` the parts
      that match are highlighted on the context lines and nothing on the
      selected ones, as in grep
- [x] With `-o` each part is highlighted, and with `-c` and `-l` the file
      name is coloured
- [ ] An empty `NO_COLOR` leaves colour on, as the NO_COLOR convention has
      it. Today `NO_COLOR` set to nothing turns colour off like any other
      value
- [ ] `GREP_COLORS` sets the colours, as in grep. Today it is not read
- [ ] A test that `auto` colours on a terminal and that `NO_COLOR` and
      `TERM=dumb` turn it off there. Today the tests see piped output only,
      and this was checked by hand on a pseudo-terminal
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
