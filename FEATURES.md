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
      not open the inputs after it. The files under a folder are the
      exception since they are searched on several threads; see stage 6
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
- [x] `-w` matches whole words only, as in grep: a match counts where no
      letter, digit or underscore comes right before it or right after it
- [x] With `-w`, `-o` prints the whole words and colours mark them
- [ ] With `-w`, a match that starts or ends with something that is not a
      word character is found next to a byte that is not valid UTF-8, as
      in grep. Today `-w @home` does not match the line `\xff@home`.
      `-w home` does match `\xffhome`
- [x] `-x` selects only the lines that the pattern matches from end to
      end, as in grep. `-w` adds nothing to it
- [x] `-F` treats the pattern as a fixed string, not a regex
- [x] With `-F`, a pattern that is not valid UTF-8 is searched for as the
      bytes it is
- [ ] `-F` takes text of any length. Today, with `-i`, text of tens of
      thousands of letters outside ASCII, or of `k` or `s`, is turned down
      as too big to compile
- [x] A newline in the pattern separates several patterns, as in grep. A
      line matching any of them is selected, with and without `-F`
- [x] `-e PATTERN` can be given several times; a line matching any of them is
      selected
- [x] With `-e`, every argument that is not an option is a file
- [x] `-e` takes a pattern that starts with `-`
- [x] `-e=foo` searches for `=foo`, as in grep, also among other short
      options as in `-ne=foo`. `--regexp=foo` searches for `foo`
- [x] `-A=1`, `-B=1`, `-C=1` and `-m=1` are wrong usage with exit code 2, as
      in grep, which takes `=1` as the value. So is `-j=1`: a `=` right
      after any short option is part of its value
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
- [x] Every other file is searched, apart from binary files and from
      what git ignores (stage 7)
- [x] `--include GLOB` searches only the files under a folder whose name
      matches, and `--exclude GLOB` leaves out the ones whose name does.
      Both can be given several times and together, and a file that both
      match is left out
- [x] A file named on the command line is searched whatever the globs say
- [x] A glob that cannot be used is reported on stderr with exit code 2
      before any input is read. So are an empty glob and one with a `/`
- [ ] `--exclude-dir GLOB` leaves out the folders whose name matches, as in
      grep. Today a glob is tried on files only, so a folder such as
      `target` cannot be left out by name on the command line. A line in
      a `.ignore` file leaves it out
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
- [x] Slashes in a row at the end of a folder are printed as one, as in
      grep: `tree/sub/a.txt` for `tree//` and `./a.txt` for `.//`. Slashes
      in a row in the middle, as in `tree//sub`, are printed by both, and
      so is the folder as it was given in a message about the folder
      itself
- [x] A file or folder that cannot be read is reported on stderr, the search
      continues, and the exit code is 2
- [ ] With `-r` and no path, the message about a folder that cannot be read
      names it as its files are named and as grep names it:
      `minigrep: locked: Permission denied`. Today it has a `./` in front,
      as in `minigrep: ./locked: Permission denied`, and so has the message
      about a line of an ignore file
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

The timing comes first. The others are candidates, kept only if the
measurement shows they help.

- [x] A timing of one large file against `grep`: no line, few lines and
      many lines that match, on short lines and on ordinary ones. It was run
      by hand, and the numbers are in `DESIGN.md` under "Passing over lines
      in blocks"
- [ ] A repeatable timing run on a large file and on a large folder tree,
      compared with `grep` and `grep -r`. Today every timing is run by
      hand with scripts in `scratch/`, which git does not keep. Blocks
      against line by line can be timed only with a switch that is put
      into the source for it and taken out again
- [x] Lines that do not match are passed over a block at a time, without
      being read one by one. A search that no line or few lines match takes
      the time grep takes, where it took up to 19 times as long
- [x] With several patterns, a block is searched for all of them in one pass
- [ ] A pattern with `^` or `$` and no text to look for, such as `^$`,
      `^\s*$` and `^[0-9]+`, gains from blocks too. Today every line is read
      for it, because a search of the block took up to 2.3 times as long on
      lines of 70 bytes. With the one search of a block there is now,
      `^[0-9]+` took half the time of its lines and `^$` 2.6 times as long
- [ ] A regex with `\b` gains from blocks in text that is not ASCII. Today a
      block ends before the first line with a byte outside ASCII
- [ ] Reading a line costs less where many lines match, and with `-v`.
      Today each such line is copied out of the read buffer and matched on
      its own: on short lines, 1.3 times the time grep takes when every
      line matches and 3 times with `-c` when four lines in ten do
- [ ] Buffer sizes for reading files and writing output
- [x] A timing of `-r` on a tree of 6,000 files against `grep -r`. It was
      run by hand, and the numbers are in `DESIGN.md` under "Searching on
      several threads"
- [x] With `-r`, the files found under a folder are searched on several
      threads, with the output in file-name order as before. On four cores
      a folder search takes 0.4 times the time it took
- [ ] The walk of the folders takes less time, or is spread over threads.
      Today it is on one thread and takes a third of the time of a folder
      search on one thread, which is most of what is left on four cores.
      `find` walks the same tree in half the time. These are the times
      with `--no-ignore`. With ignore rules the walk takes more: see
      stage 7
- [x] `-j NUM` (`--threads`) sets the number of threads of a folder
      search, with the first one counted. `-j 1` searches the files in
      turn on one thread, and `-j 0` leaves the number to the machine
- [ ] `-j 2` gains more over `-j 1`. Today it takes 0.8 to 1.0 times as
      long: the first thread mostly waits while the one other thread
      searches
- [ ] Files that are named on the command line are searched on several
      threads too. Today they are searched in turn, with and without `-r`
- [x] Whether a line matches any of several patterns takes one search of
      the line, in place of one for each pattern. With 16 patterns a count
      takes 0.25 times the time it took, and 1.3 times what one pattern
      takes
- [x] With eight patterns or more, the parts of a line are looked for only
      for the patterns that match the line
- [ ] The parts of a line take one search with several patterns too. Today
      `-o` and colours take 1.2 times as long with two patterns as with
      one and 1.8 times with 16, and a pattern that is on the line is
      searched for on its own
- [x] A pattern with `^` or `$` and text that is on many lines, such as
      `^[a-z]+ the`, takes no longer in blocks than line by line: 0.049 s
      where it took 0.324 s, on 30 MB. A block where the text is on more
      than one line in eight is not searched, and its lines are read
- [x] The lines before a match in a block are searched once, where they
      were searched twice, for a pattern that cannot match a newline
- [ ] A pattern with `^` or `$` whose text is on one line in four to
      eight is searched for in blocks where that is faster. Today the
      lines are read, and for `^[a-z]+ text` blocks would take 0.6 to 0.8
      times as long
- [ ] A pattern with `^` and one or two characters of text, such as
      `^of`, is searched for in blocks. Today every line is read for it,
      and a block took half the time
- [ ] The search knows, and does not guess from timings of a few shapes,
      which text of a pattern the regex crate looks for in a block. Today
      a pattern of a shape that was not timed can still take longer in
      blocks than line by line
- [ ] With `-i`, two patterns take what one takes. Today they take 1.5
      times as long where many lines match. More patterns take no longer
      than two
- [ ] With `-r`, `-q` opens no file after the one with the first selected
      line, as before there were threads and as with `-j 1`. Today other
      threads have opened files ahead by then: 49 of 60 small files that
      all match, on four cores, where one would do
- [ ] `-j` above the number of cores costs nothing. Today `-j 8` on four
      cores took 1.3 and 1.5 times as long as `-j 4` in two timings where
      no line matches, and about the same where many do. Not looked into
- [ ] A pattern that is one short piece thousands of times over is found
      as fast as in grep. Today 20,000 times `a`, with `-F` or without,
      takes 2.5 s to find in a line that holds it, where grep takes
      0.6 s, and twice the length takes three to four times as long.
      Ordinary text of 60,000 characters as the pattern takes 0.09 s
- [ ] A pattern that starts with `.*`, such as `.*end`, is found as fast
      as in grep. Today it takes twice as long, with `-x` and without:
      0.068 s against 0.034 s with `-c` on 30 MB. `end$` takes half the
      time grep takes. Not looked into
- [ ] A pattern with a wildcard, a wide class or a repetition in front of
      its text, such as `.foo`, `\w+foo` and `[a-z]+foo`, is found as fast
      as in grep where the text is rare. Today it takes 3 to 9 times as
      long with `-c` when no line matches: 0.065 s against 0.007 s for
      `.zzz` and 0.067 s for `\w+zzz` on 30 MB of text, and 0.075 s
      against 0.023 s for `\w+Exception` on 33 MB of source code. `zzz`
      alone takes 0.01 s, and so does `[a-z]zzz`, with one character of
      a short class in front. `\wzzz`, `\Szzz`, `[^q]zzz` and `.*zzz` are
      slow the same way. Timed by hand, best of 9. Not looked into
- [ ] A pattern with `^` or `$` and a `|` gains from blocks as one
      without the `|` does. Today a `|` anywhere in such a pattern has
      every line read for it, whatever text its branches hold: with `-c`
      on 30 MB, `water.oil.water$|^zzzz` takes 0.070 s where
      `water.oil.water$` takes 0.021 s, and `^(number|people).water.oil`
      0.044 s where `^number.water.oil` takes 0.023 s. The same two
      written as `-e water.oil.water$ -e ^zzzz` are not kept out of
      blocks and take 0.068 s all the same. Not looked into
- [ ] Several patterns with `-x` take no longer than in grep. Today
      three take 1.2 to 1.3 times as long: 0.032 s against 0.026 s on
      30 MB. Without `-x` they take a third of the time grep takes

## 7. Ignore rules and extras

- [x] The folder walker moves from `walkdir` to `ignore`, with the folder
      tests passing unchanged
- [x] A folder search leaves out the files and folders that `.gitignore`
      files, `.ignore` files and git's exclude files say to leave out. An
      ignored folder is not read. The plan was a flag to ask for this
- [x] `--no-ignore` makes a folder search take them in, and no ignore file
      is read
- [x] git's rules count where git goes by them: inside a git repository,
      and not above the top of it
- [x] A file or folder named on the command line is searched whatever the
      rules say
- [x] A hidden file stays left out without `--hidden`, also when a `!` line
      of an ignore file names it
- [x] A line of an ignore file that cannot be used gets a warning on
      stderr with its file and line number. The search continues, and the
      exit code is not changed by it
- [ ] An ignore file that cannot be read is reported. Today it is taken as
      empty without a word
- [ ] A line of an ignore file that is not valid UTF-8 is used, or
      reported. Today the file is read no further, without a word: the
      lines before it count, and the lines from it on do not
- [ ] The walk takes what it takes with `--no-ignore`, which is what it
      took before there were rules. Today it takes 1.6 times as long, and
      a folder search where the rules leave nothing out 1.6 times as long
      on four cores and 1.3 times with `-j 1`
- [ ] A check that a `.gitignore` outside any git repository is not gone
      by. Today it is neither tested nor tried by hand: every folder that
      can be written to here is inside the repository of minigrep
- [ ] `walkdir` is taken out of `Cargo.toml`. Today it is still named
      there, and nothing in `src/` uses it
- [ ] File-type filters
- [ ] Truncating very long lines in the output
- [ ] Column number of the first match on a line
