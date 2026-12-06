//! Command-line arguments, and turning them into the plain option structs the other modules take.

use std::ffi::OsString;
use std::path::PathBuf;

use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::Parser;

use crate::{matcher, printer};

/// Search a file for lines that match a regex pattern.
#[derive(Debug, Parser)]
// A repeated flag is accepted, as grep does, so `-n` on top of an alias that
// already has `-n` is not an error.
#[command(args_override_self = true)]
pub struct Args {
    /// Regex pattern to search for
    // Not a `String`, so that `main.rs` reports a pattern that is not valid
    // UTF-8 in the same form as the other pattern errors.
    #[arg(value_name = "PATTERN")]
    pub pattern: OsString,

    /// File to search
    #[arg(value_name = "FILE")]
    pub path: PathBuf,

    /// Ignore case when matching
    #[arg(short = 'i', long)]
    pub ignore_case: bool,

    /// Print the line number before each line
    #[arg(short = 'n', long)]
    pub line_number: bool,
}

impl Args {
    /// Parses the command line. `--help` prints the help and exits here, as
    /// `Parser::parse` does. Wrong usage comes back as a one-line message.
    pub fn from_command_line() -> Result<Args, String> {
        Args::try_parse().map_err(|err| {
            if !err.use_stderr() {
                err.exit();
            }
            usage_error(&err)
        })
    }

    pub fn matcher_options(&self) -> matcher::Options {
        matcher::Options {
            ignore_case: self.ignore_case,
        }
    }

    pub fn printer_options(&self) -> printer::Options {
        printer::Options {
            line_number: self.line_number,
        }
    }
}

fn usage_error(err: &clap::Error) -> String {
    format!("{}; try 'minigrep --help'", problem(err))
}

/// What was wrong with the command line, on one line.
fn problem(err: &clap::Error) -> String {
    if err.kind() == ErrorKind::MissingRequiredArgument {
        if let Some(ContextValue::Strings(names)) = err.get(ContextKind::InvalidArg) {
            let noun = if names.len() == 1 {
                "argument"
            } else {
                "arguments"
            };
            return format!("missing {noun} {}", names.join(" "));
        }
    }
    // clap's own message says what was wrong in its first paragraph. Tips and
    // the usage text follow in later ones.
    let message = err.render().to_string();
    let first = message.split("\n\n").next().unwrap_or_default();
    let first = first.strip_prefix("error: ").unwrap_or(first);
    first.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn argument_definition_is_valid() {
        Args::command().debug_assert();
    }

    #[test]
    fn flags_are_off_by_default() {
        let args = Args::try_parse_from(["minigrep", "foo", "a.txt"]).unwrap();
        assert_eq!(args.pattern, "foo");
        assert_eq!(args.path, PathBuf::from("a.txt"));
        assert!(!args.matcher_options().ignore_case);
        assert!(!args.printer_options().line_number);
    }

    #[test]
    fn short_and_long_flags_reach_the_option_structs() {
        for flags in [&["-i", "-n"][..], &["-in"], &["--ignore-case", "--line-number"]] {
            let argv = ["minigrep"].iter().chain(flags).chain(&["foo", "a.txt"]);
            let args = Args::try_parse_from(argv).unwrap();
            assert!(args.matcher_options().ignore_case, "{flags:?}");
            assert!(args.printer_options().line_number, "{flags:?}");
        }
    }

    #[test]
    fn a_repeated_flag_is_accepted() {
        let args = Args::try_parse_from(["minigrep", "-i", "-n", "-i", "-nn", "foo", "a.txt"]);
        let args = args.unwrap();
        assert!(args.ignore_case);
        assert!(args.line_number);
    }

    #[test]
    fn wrong_usage_is_one_line_that_points_at_help() {
        let cases: &[(&[&str], &str)] = &[
            (&[], "missing arguments <PATTERN> <FILE>"),
            (&["foo"], "missing argument <FILE>"),
            (&["-n"], "missing arguments <PATTERN> <FILE>"),
            (&["-x", "foo", "a.txt"], "unexpected argument '-x' found"),
            (
                &["--ignore-cas", "foo", "a.txt"],
                "unexpected argument '--ignore-cas' found",
            ),
            (
                &["foo", "a.txt", "b.txt"],
                "unexpected argument 'b.txt' found",
            ),
            (
                &["--line-number=3", "foo", "a.txt"],
                "unexpected value '3' for '--line-number' found; no more were expected",
            ),
            (
                &["foo", ""],
                "a value is required for '<FILE>' but none was supplied",
            ),
            (
                &["--bo\ngus", "foo", "a.txt"],
                "unexpected argument '--bo gus' found",
            ),
        ];
        for &(args, problem) in cases {
            let argv = ["minigrep"].iter().chain(args);
            let err = Args::try_parse_from(argv).unwrap_err();
            assert!(err.use_stderr(), "{args:?}");
            assert_eq!(
                usage_error(&err),
                format!("{problem}; try 'minigrep --help'"),
                "{args:?}"
            );
        }
    }

    #[test]
    fn help_is_not_wrong_usage() {
        for flag in ["--help", "-h"] {
            let err = Args::try_parse_from(["minigrep", flag]).unwrap_err();
            assert!(!err.use_stderr(), "{flag}");
        }
    }
}
