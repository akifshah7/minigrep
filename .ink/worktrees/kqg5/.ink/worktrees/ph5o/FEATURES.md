# minigrep features

Everything planned, grouped into stages that are built in this order. An item
is ticked when it works and its tests pass. Nothing is built yet: the binary
only prints its name.

The reasons behind the design are in `DESIGN.md`. Flag names follow grep where
grep has one.

## 1. Core search

- [ ] `minigrep PATTERN FILE` prints every line of the file that matches the
      regex pattern
- [ ] Lines are printed byte-exact, including lines that are not valid UTF-8
- [ ] Lines ending in `\n` or `\r\n`, a last line with no line ending, and
      empty files are all handled
- [ ] Exit code 0 when something matched, 1 when nothing matched, 2 on an error
- [ ] Errors go to stderr and name the file
- [ ] An invalid pattern is reported on stderr with exit code 2
- [ ] `--help`, and exit code 2 for wrong usage
- [ ] A closed output pipe (`minigrep foo file | head`) ends the run quietly

## 2. Inputs and output modes

- [ ] Several file paths, searched in the order given
- [ ] Each line is prefixed with its file name when more than one file is
      searched
- [ ] Standard input is searched when no path is given
- [ ] `-` as a path means standard input
- [ ] A file that cannot be read is reported on stderr, the other files are
      still searched, and the exit code is 2
- [ ] `-n` prints line numbers
- [ ] `-c` prints the number of matching lines per file
- [ ] `-l` prints only the names of files that have a match
- [ ] `-q` prints nothing and only sets the exit code

## 3. Patterns

- [ ] `-i` ignores case
- [ ] `-F` treats the pattern as a fixed string, not a regex
- [ ] `-w` matches whole words only
- [ ] `-v` selects the lines that do not match
- [ ] `-e PATTERN` can be given several times; a line matching any of them is
      selected

## 4. Searching folders

- [ ] A folder given as a path is searched recursively, with no `-r` flag
- [ ] Every file is searched, including hidden files
- [ ] Files are visited in file-name order within each folder
- [ ] File and folder paths can be mixed, and are searched in the order given
- [ ] Each line is prefixed with its file path
- [ ] A file or folder that cannot be read is reported on stderr, the search
      continues, and the exit code is 2
- [ ] Binary files are detected by a NUL byte in the first chunk read (what is
      printed for them is not decided yet)
- [ ] Symlinks during folder search (follow or not is not decided yet)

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

## 7. Ignore rules and extras

- [ ] The folder walker moves from `walkdir` to `ignore`, with the folder
      tests passing unchanged
- [ ] An opt-in flag to respect `.gitignore`, `.ignore` and git's exclude files
- [ ] An opt-in flag to skip hidden files
- [ ] Include and exclude globs for file names
- [ ] File-type filters
- [ ] Truncating very long lines in the output
- [ ] Column number of the first match on a line
