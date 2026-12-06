# Changelog

Changes to minigrep, newest first.

## Unreleased

No features yet. The binary only prints its name.

### Added

- `DESIGN.md`, recording the design decisions and the reasons behind them.
- `FEATURES.md`, the checklist of planned features in seven stages.
- The six-module skeleton in `src/`: `main.rs`, `cli.rs`, `walk.rs`,
  `matcher.rs`, `search.rs` and `printer.rs`. All but `main.rs` are empty.
- The end-to-end test crate in `tests/cli`, with its temp-dir and command
  helpers and one placeholder test.
