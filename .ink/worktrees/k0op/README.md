# minigrep

A small grep-style search tool in Rust.

It searches one file for a regex pattern and prints the matching lines, with `-n` for line numbers and `-i` to ignore case. The rest of the plan is in `FEATURES.md`.

    cargo run -- PATTERN FILE

The crates in `Cargo.toml` are ones I am considering, not decisions. I work offline, so they are fetched ahead of time.
