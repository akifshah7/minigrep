# minigrep

A small grep-style search tool in Rust.

It searches one or more files for a regex pattern and prints the matching lines, with `-n` for line numbers, `-i` to ignore case, `-F` to take the pattern as plain text, `-e` to give several patterns, `-v` to select the lines that do not match, `-c` to print only the number of selected lines, `-l` to print only the names of the files that have one and `-q` to print nothing and only set the exit code. When several files are given, each line is prefixed with its file name. With no file, or for the file name `-`, it searches standard input. The rest of the plan is in `FEATURES.md`.

    cargo run -- PATTERN [FILE]...
    cargo run -- -e PATTERN [-e PATTERN]... [FILE]...

The crates in `Cargo.toml` are ones I am considering, not decisions. I work offline, so they are fetched ahead of time.
