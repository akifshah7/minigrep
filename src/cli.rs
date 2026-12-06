//! Command-line arguments, and turning them into the plain option structs the other modules take.

use std::ffi::OsString;
use std::path::PathBuf;

use clap::builder::{OsStringValueParser, TypedValueParser};
use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::Parser;

use crate::{matcher, printer, search};

/// Search files or standard input for lines that match a regex pattern.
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

    /// Files to search, in the order given. With no file, or for `-`,
    /// standard input is searched
    // clap's parser for paths turns an empty name down as wrong usage. Taken
    // as it is, the name reaches the search and is reported as a file that
    // does not exist, with the other files still searched.
    #[arg(
        value_name = "FILE",
        value_parser = OsStringValueParser::new().map(PathBuf::from)
    )]
    pub paths: Vec<PathBuf>,

    /// Print only the number of selected lines in each file
    #[arg(short = 'c', long)]
    pub count: bool,

    /// Ignore case when matching
    #[arg(short = 'i', long)]
    pub ignore_case: bool,

    /// Print only the names of the files that have a selected line
    #[arg(short = 'l', long)]
    pub files_with_matches: bool,

    /// Print the line number before each line
    #[arg(short = 'n', long)]
    pub line_number: bool,

    /// Print nothing; only set the exit code
    #[arg(short = 'q', long, visible_alias = "silent")]
    pub quiet: bool,

    /// Select the lines that do not match
    #[arg(short = 'v', long)]
    pub invert_match: bool,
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

    pub fn search_options(&self) -> search::Options {
        // As in grep, `-q` wins over `-l` and `-l` over `-c`, in any order.
        let output = if self.quiet {
            search::Output::Quiet
        } else if self.files_with_matches {
            search::Output::FileName
        } else if self.count {
            search::Output::Count
        } else {
            search::Output::Lines
        };
        search::Options {
            output,
            invert: self.invert_match,
        }
    }

    pub fn printer_options(&self) -> printer::Options {
        printer::Options {
            // As in grep, this goes by how many files were named, not by how
            // many of them could be read.
            file_name: self.paths.len() > 1,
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
    use crate::search::Output;
    use clap::CommandFactory;

    #[test]
    fn argument_definition_is_valid() {
        Args::command().debug_assert();
    }

    #[test]
    fn flags_are_off_by_default() {
        let args = Args::try_parse_from(["minigrep", "foo", "a.txt"]).unwrap();
        assert_eq!(args.pattern, "foo");
        assert_eq!(args.paths, [PathBuf::from("a.txt")]);
        assert!(!args.matcher_options().ignore_case);
        assert!(matches!(args.search_options().output, Output::Lines));
        assert!(!args.search_options().invert);
        assert!(!args.printer_options().line_number);
    }

    #[test]
    fn the_files_can_be_left_out() {
        let args = Args::try_parse_from(["minigrep", "-n", "foo"]).unwrap();
        assert_eq!(args.pattern, "foo");
        assert!(args.paths.is_empty());
        assert!(!args.printer_options().file_name);
    }

    #[test]
    fn a_lone_dash_is_a_file_argument() {
        for argv in [&["minigrep", "foo", "-"][..], &["minigrep", "foo", "--", "-"]] {
            let args = Args::try_parse_from(argv).unwrap();
            assert_eq!(args.paths, [PathBuf::from("-")], "{argv:?}");
        }
        let args = Args::try_parse_from(["minigrep", "-n", "foo", "a.txt", "-", "-i"]).unwrap();
        assert_eq!(args.paths, ["a.txt", "-"].map(PathBuf::from));
        assert!(args.ignore_case);
    }

    #[test]
    fn an_empty_file_name_is_a_file_argument() {
        let args = Args::try_parse_from(["minigrep", "foo", ""]).unwrap();
        assert_eq!(args.paths, [PathBuf::from("")]);
        assert!(!args.printer_options().file_name);

        let args = Args::try_parse_from(["minigrep", "foo", "a.txt", "", "b.txt", ""]).unwrap();
        assert_eq!(args.paths, ["a.txt", "", "b.txt", ""].map(PathBuf::from));
        assert!(args.printer_options().file_name);
    }

    #[test]
    fn several_files_are_kept_in_the_order_given() {
        let args = Args::try_parse_from(["minigrep", "foo", "b.txt", "a.txt", "b.txt"]).unwrap();
        assert_eq!(args.pattern, "foo");
        let expected = ["b.txt", "a.txt", "b.txt"].map(PathBuf::from);
        assert_eq!(args.paths, expected);
    }

    #[test]
    fn flags_can_come_between_the_files() {
        let args = Args::try_parse_from(["minigrep", "foo", "-n", "a.txt", "-i", "b.txt"]);
        let args = args.unwrap();
        assert_eq!(args.paths, ["a.txt", "b.txt"].map(PathBuf::from));
        assert!(args.ignore_case);
        assert!(args.line_number);
    }

    #[test]
    fn file_names_are_printed_only_when_several_files_are_named() {
        let one = Args::try_parse_from(["minigrep", "foo", "a.txt"]).unwrap();
        assert!(!one.printer_options().file_name);
        let two = Args::try_parse_from(["minigrep", "foo", "a.txt", "b.txt"]).unwrap();
        assert!(two.printer_options().file_name);
        let same_twice = Args::try_parse_from(["minigrep", "foo", "a.txt", "a.txt"]).unwrap();
        assert!(same_twice.printer_options().file_name);
    }

    #[test]
    fn short_and_long_flags_reach_the_option_structs() {
        let cases: [&[&str]; 3] = [
            &["-c", "-i", "-n", "-v"],
            &["-cinv"],
            &["--count", "--ignore-case", "--line-number", "--invert-match"],
        ];
        for flags in cases {
            let argv = ["minigrep"].iter().chain(flags).chain(&["foo", "a.txt"]);
            let args = Args::try_parse_from(argv).unwrap();
            assert!(args.matcher_options().ignore_case, "{flags:?}");
            let output = args.search_options().output;
            assert!(matches!(output, Output::Count), "{flags:?}");
            assert!(args.search_options().invert, "{flags:?}");
            assert!(args.printer_options().line_number, "{flags:?}");
        }
    }

    #[test]
    fn files_with_matches_reaches_the_search_options() {
        for flag in ["-l", "--files-with-matches"] {
            let args = Args::try_parse_from(["minigrep", flag, "foo", "a.txt"]).unwrap();
            let output = args.search_options().output;
            assert!(matches!(output, Output::FileName), "{flag}");
        }
    }

    #[test]
    fn quiet_reaches_the_search_options() {
        for flag in ["-q", "--quiet", "--silent"] {
            let args = Args::try_parse_from(["minigrep", flag, "foo", "a.txt"]).unwrap();
            let output = args.search_options().output;
            assert!(matches!(output, Output::Quiet), "{flag}");
        }
    }

    #[test]
    fn quiet_wins_over_files_with_matches_and_count() {
        for flags in [&["-q", "-l"][..], &["-l", "-q"], &["-cq"], &["-qc"], &["-lcq"]] {
            let argv = ["minigrep"].iter().chain(flags).chain(&["foo", "a.txt"]);
            let args = Args::try_parse_from(argv).unwrap();
            let output = args.search_options().output;
            assert!(matches!(output, Output::Quiet), "{flags:?}");
        }
    }

    #[test]
    fn files_with_matches_wins_over_count() {
        for flags in [&["-l", "-c"][..], &["-c", "-l"], &["-cl"], &["-lc"]] {
            let argv = ["minigrep"].iter().chain(flags).chain(&["foo", "a.txt"]);
            let args = Args::try_parse_from(argv).unwrap();
            let output = args.search_options().output;
            assert!(matches!(output, Output::FileName), "{flags:?}");
        }
    }

    #[test]
    fn a_repeated_flag_is_accepted() {
        let flags = [
            "-i", "-n", "-c", "-v", "-l", "-q", "-i", "-nn", "-cc", "-vv", "-ll", "-qq",
        ];
        let argv = ["minigrep"].iter().chain(&flags).chain(&["foo", "a.txt"]);
        let args = Args::try_parse_from(argv).unwrap();
        assert!(args.count);
        assert!(args.files_with_matches);
        assert!(args.quiet);
        assert!(args.invert_match);
        assert!(args.ignore_case);
        assert!(args.line_number);
    }

    #[test]
    fn wrong_usage_is_one_line_that_points_at_help() {
        let cases: &[(&[&str], &str)] = &[
            (&[], "missing argument <PATTERN>"),
            (&["-n"], "missing argument <PATTERN>"),
            (&["-x", "foo", "a.txt"], "unexpected argument '-x' found"),
            (
                &["--ignore-cas", "foo", "a.txt"],
                "unexpected argument '--ignore-cas' found",
            ),
            (
                &["--line-number=3", "foo", "a.txt"],
                "unexpected value '3' for '--line-number' found; no more were expected",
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
