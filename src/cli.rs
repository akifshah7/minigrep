//! Command-line arguments, and turning them into the plain option structs the other modules take.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use clap::builder::{OsStringValueParser, TypedValueParser};
use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::{ArgAction, Parser};

use crate::{matcher, printer, search, walk};

/// Search files or standard input for lines that match a regex pattern.
#[derive(Debug, Parser)]
// A repeated flag is accepted, as grep does, so `-n` on top of an alias that
// already has `-n` is not an error.
#[command(
    args_override_self = true,
    override_usage = "minigrep [OPTIONS] <PATTERN> [FILE]...\n       \
                      minigrep [OPTIONS] -e <PATTERN>... [FILE]..."
)]
pub struct Args {
    /// Pattern to search for: a regex, or plain text with `-F`. A newline
    /// separates several patterns, and a line that matches any of them is
    /// selected. Left out when `-e` gives the pattern
    // Not a `String`: with `-F` the pattern can be any bytes, and a regex
    // that is not valid UTF-8 is reported in the same form as the other
    // pattern errors.
    //
    // With `-e` this holds the first file. `patterns` and `files` sort that
    // out, and are what the rest of the program goes by.
    #[arg(value_name = "PATTERN", required_unless_present = "regexp")]
    pattern: Option<OsString>,

    /// Files to search, in the order given, and folders with `-r`. For `-`,
    /// and with no file unless `-r` is given, standard input is searched
    // clap's parser for paths turns an empty name down as wrong usage. Taken
    // as it is, the name reaches the search and is reported as a file that
    // does not exist, with the other files still searched.
    #[arg(
        value_name = "FILE",
        value_parser = OsStringValueParser::new().map(PathBuf::from)
    )]
    paths: Vec<PathBuf>,

    /// With `-r`, search the binary files found under a folder too, and
    /// report the ones that match as `binary file matches`. One that is
    /// given as a file is always searched
    #[arg(long)]
    pub binary: bool,

    /// Print only the number of selected lines in each file
    #[arg(short = 'c', long)]
    pub count: bool,

    /// Pattern to search for. Can be given several times, and a line that
    /// matches any of the patterns is selected. Also the way to give a
    /// pattern that starts with `-`
    #[arg(
        short = 'e',
        long,
        value_name = "PATTERN",
        action = ArgAction::Append,
        allow_hyphen_values = true
    )]
    regexp: Vec<OsString>,

    /// With `-r`, leave out the files under a folder whose name matches
    /// GLOB, as in `--exclude '*.lock'`. Can be given several times. A file
    /// that both `--include` and `--exclude` match is left out
    #[arg(long, value_name = "GLOB", action = ArgAction::Append)]
    exclude: Vec<String>,

    /// Take the pattern as plain text, not as a regex
    #[arg(short = 'F', long)]
    pub fixed_strings: bool,

    /// With `-r`, search hidden files and folders too: the ones whose name
    /// starts with a dot. One that is given as a file is always searched
    #[arg(long)]
    pub hidden: bool,

    /// Ignore case when matching
    #[arg(short = 'i', long)]
    pub ignore_case: bool,

    /// With `-r`, search only the files under a folder whose name matches
    /// GLOB, as in `--include '*.rs'`. Can be given several times, and a
    /// name that matches any of the globs will do. One that is given as a
    /// file is always searched
    #[arg(long, value_name = "GLOB", action = ArgAction::Append)]
    include: Vec<String>,

    /// Print only the names of the files that have a selected line
    #[arg(short = 'l', long)]
    pub files_with_matches: bool,

    /// Print the line number before each line
    #[arg(short = 'n', long)]
    pub line_number: bool,

    /// Print nothing; only set the exit code
    #[arg(short = 'q', long, visible_alias = "silent")]
    pub quiet: bool,

    /// Search the files under each folder given, in file-name order, and
    /// under the working directory when no file is given. Hidden files and
    /// folders and binary files are left out, and symlinks found in a folder
    /// are not followed
    #[arg(short = 'r', long)]
    pub recursive: bool,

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

    /// The pattern arguments, in the order given: each `-e`, or else the
    /// first argument that is not an option.
    pub fn patterns(&self) -> Vec<&OsStr> {
        if self.regexp.is_empty() {
            self.pattern.iter().map(OsString::as_os_str).collect()
        } else {
            self.regexp.iter().map(OsString::as_os_str).collect()
        }
    }

    /// The files to search, in the order given. As in grep, with `-e` every
    /// argument that is not an option is a file.
    pub fn files(&self) -> Vec<&Path> {
        let first = self.pattern.as_ref().filter(|_| !self.regexp.is_empty());
        let first = first.into_iter().map(Path::new);
        first.chain(self.paths.iter().map(PathBuf::as_path)).collect()
    }

    pub fn matcher_options(&self) -> matcher::Options {
        matcher::Options {
            ignore_case: self.ignore_case,
            fixed_strings: self.fixed_strings,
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
            binary: search::Binary::Report,
        }
    }

    /// The options for a file that was not named, but found under a folder.
    /// They differ in what is done about a binary file.
    pub fn search_options_under_a_folder(&self) -> search::Options {
        let binary = if self.binary {
            search::Binary::Report
        } else {
            search::Binary::Skip
        };
        search::Options {
            binary,
            ..self.search_options()
        }
    }

    pub fn walk_options(&self) -> walk::Options {
        walk::Options {
            recursive: self.recursive,
            hidden: self.hidden,
            include: self.include.clone(),
            exclude: self.exclude.clone(),
        }
    }

    pub fn printer_options(&self) -> printer::Options {
        printer::Options {
            // As in grep, this goes by how many files were named, not by how
            // many of them could be read. `main.rs` turns it on for a folder,
            // which only the file system can tell from a file.
            file_name: self.files().len() > 1,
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
        assert_eq!(args.patterns(), ["foo"]);
        assert_eq!(args.files(), [PathBuf::from("a.txt")]);
        assert!(!args.matcher_options().ignore_case);
        assert!(!args.matcher_options().fixed_strings);
        assert!(matches!(args.search_options().output, Output::Lines));
        assert!(!args.search_options().invert);
        assert!(!args.printer_options().line_number);
    }

    #[test]
    fn the_files_can_be_left_out() {
        let args = Args::try_parse_from(["minigrep", "-n", "foo"]).unwrap();
        assert_eq!(args.patterns(), ["foo"]);
        assert!(args.files().is_empty());
        assert!(!args.printer_options().file_name);
    }

    #[test]
    fn a_lone_dash_is_a_file_argument() {
        for argv in [&["minigrep", "foo", "-"][..], &["minigrep", "foo", "--", "-"]] {
            let args = Args::try_parse_from(argv).unwrap();
            assert_eq!(args.files(), [PathBuf::from("-")], "{argv:?}");
        }
        let args = Args::try_parse_from(["minigrep", "-n", "foo", "a.txt", "-", "-i"]).unwrap();
        assert_eq!(args.files(), ["a.txt", "-"].map(PathBuf::from));
        assert!(args.ignore_case);
    }

    #[test]
    fn an_empty_file_name_is_a_file_argument() {
        let args = Args::try_parse_from(["minigrep", "foo", ""]).unwrap();
        assert_eq!(args.files(), [PathBuf::from("")]);
        assert!(!args.printer_options().file_name);

        let args = Args::try_parse_from(["minigrep", "foo", "a.txt", "", "b.txt", ""]).unwrap();
        assert_eq!(args.files(), ["a.txt", "", "b.txt", ""].map(PathBuf::from));
        assert!(args.printer_options().file_name);
    }

    #[test]
    fn several_files_are_kept_in_the_order_given() {
        let args = Args::try_parse_from(["minigrep", "foo", "b.txt", "a.txt", "b.txt"]).unwrap();
        assert_eq!(args.patterns(), ["foo"]);
        let expected = ["b.txt", "a.txt", "b.txt"].map(PathBuf::from);
        assert_eq!(args.files(), expected);
    }

    #[test]
    fn flags_can_come_between_the_files() {
        let args = Args::try_parse_from(["minigrep", "foo", "-n", "a.txt", "-i", "b.txt"]);
        let args = args.unwrap();
        assert_eq!(args.files(), ["a.txt", "b.txt"].map(PathBuf::from));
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
    fn fixed_strings_reaches_the_matcher_options() {
        for flags in [&["-F"][..], &["--fixed-strings"], &["-Fi"], &["-vFn"]] {
            let argv = ["minigrep"].iter().chain(flags).chain(&["foo(", "a.txt"]);
            let args = Args::try_parse_from(argv).unwrap();
            assert!(args.matcher_options().fixed_strings, "{flags:?}");
            assert_eq!(args.patterns(), ["foo("], "{flags:?}");
        }
    }

    #[test]
    fn e_gives_the_patterns_and_every_other_argument_is_a_file() {
        let args = Args::try_parse_from(["minigrep", "-e", "foo", "-e", "bar", "a.txt", "b.txt"]);
        let args = args.unwrap();
        assert_eq!(args.patterns(), ["foo", "bar"]);
        assert_eq!(args.files(), ["a.txt", "b.txt"].map(PathBuf::from));
        assert!(args.printer_options().file_name);

        let args = Args::try_parse_from(["minigrep", "-e", "foo", "a.txt"]).unwrap();
        assert_eq!(args.patterns(), ["foo"]);
        assert_eq!(args.files(), [PathBuf::from("a.txt")]);
        assert!(!args.printer_options().file_name);

        let args = Args::try_parse_from(["minigrep", "-e", "foo"]).unwrap();
        assert_eq!(args.patterns(), ["foo"]);
        assert!(args.files().is_empty());
    }

    #[test]
    fn e_can_be_written_in_every_way_an_option_with_a_value_can() {
        let cases: [&[&str]; 6] = [
            &["-e", "foo", "a.txt"],
            &["-efoo", "a.txt"],
            &["--regexp", "foo", "a.txt"],
            &["--regexp=foo", "a.txt"],
            &["a.txt", "-e", "foo"],
            &["-ne", "foo", "a.txt"],
        ];
        for argv in cases {
            let args = Args::try_parse_from(["minigrep"].iter().chain(argv)).unwrap();
            assert_eq!(args.patterns(), ["foo"], "{argv:?}");
            assert_eq!(args.files(), [PathBuf::from("a.txt")], "{argv:?}");
        }
    }

    #[test]
    fn e_keeps_its_patterns_in_the_order_given_also_when_one_is_repeated() {
        let argv = ["minigrep", "-e", "b", "a.txt", "-e", "a", "-n", "-e", "b", "-e", ""];
        let args = Args::try_parse_from(argv).unwrap();
        assert_eq!(args.patterns(), ["b", "a", "b", ""]);
        assert_eq!(args.files(), [PathBuf::from("a.txt")]);
        assert!(args.line_number);
    }

    #[test]
    fn e_takes_a_pattern_that_starts_with_a_dash() {
        // (arguments, patterns, files)
        let cases: &[(&[&str], &[&str], &[&str])] = &[
            (&["-e", "-x", "a.txt"], &["-x"], &["a.txt"]),
            (&["-e", "-n", "a.txt"], &["-n"], &["a.txt"]),
            (&["-e", "--count", "a.txt"], &["--count"], &["a.txt"]),
            (&["-e", "-e", "a.txt"], &["-e"], &["a.txt"]),
            (&["-e", "-e", "-e", "-e"], &["-e", "-e"], &[]),
            (&["-e", "--", "a.txt"], &["--"], &["a.txt"]),
            (&["-e", "-", "-"], &["-"], &["-"]),
            (&["--regexp=-x", "a.txt"], &["-x"], &["a.txt"]),
            (&["--regexp", "-x", "a.txt"], &["-x"], &["a.txt"]),
            (&["-e-x", "a.txt"], &["-x"], &["a.txt"]),
            (&["-e", "foo", "--", "-x"], &["foo"], &["-x"]),
        ];
        for &(argv, patterns, files) in cases {
            let args = Args::try_parse_from(["minigrep"].iter().chain(argv)).unwrap();
            assert_eq!(args.patterns(), patterns, "{argv:?}");
            assert_eq!(args.files(), files.iter().map(Path::new).collect::<Vec<_>>(), "{argv:?}");
            assert!(!args.line_number && !args.count, "{argv:?}");
        }
    }

    #[test]
    fn without_e_a_pattern_that_starts_with_a_dash_goes_after_two_dashes() {
        let args = Args::try_parse_from(["minigrep", "--", "-x", "a.txt"]).unwrap();
        assert_eq!(args.patterns(), ["-x"]);
        assert_eq!(args.files(), [PathBuf::from("a.txt")]);
    }

    #[test]
    fn recursive_is_off_unless_asked_for() {
        let args = Args::try_parse_from(["minigrep", "foo", "folder"]).unwrap();
        assert!(!args.walk_options().recursive);
        for flags in [&["-r"][..], &["--recursive"], &["-rn"], &["-ir"], &["-r", "-r"]] {
            let argv = ["minigrep"].iter().chain(flags).chain(&["foo", "folder"]);
            let args = Args::try_parse_from(argv).unwrap();
            assert!(args.walk_options().recursive, "{flags:?}");
            assert!(!args.walk_options().hidden, "{flags:?}");
            assert_eq!(args.patterns(), ["foo"], "{flags:?}");
            assert_eq!(args.files(), [PathBuf::from("folder")], "{flags:?}");
        }
    }

    #[test]
    fn hidden_is_off_unless_asked_for_and_does_not_turn_recursive_on() {
        let args = Args::try_parse_from(["minigrep", "-r", "foo", ".git"]).unwrap();
        assert!(!args.walk_options().hidden);
        assert_eq!(args.files(), [PathBuf::from(".git")]);

        let args = Args::try_parse_from(["minigrep", "-r", "--hidden", "foo"]).unwrap();
        assert!(args.walk_options().hidden);
        assert!(args.walk_options().recursive);

        let args = Args::try_parse_from(["minigrep", "foo", "a", "--hidden", "--hidden"]).unwrap();
        assert!(args.walk_options().hidden);
        assert!(!args.walk_options().recursive);
        assert_eq!(args.files(), [PathBuf::from("a")]);
    }

    #[test]
    fn binary_files_are_reported_when_named_and_skipped_under_a_folder() {
        use crate::search::Binary;

        let args = Args::try_parse_from(["minigrep", "-r", "foo", "a"]).unwrap();
        assert!(matches!(args.search_options().binary, Binary::Report));
        let under_a_folder = args.search_options_under_a_folder();
        assert!(matches!(under_a_folder.binary, Binary::Skip));

        let args = Args::try_parse_from(["minigrep", "-r", "--binary", "foo", "a"]).unwrap();
        assert!(matches!(args.search_options().binary, Binary::Report));
        let under_a_folder = args.search_options_under_a_folder();
        assert!(matches!(under_a_folder.binary, Binary::Report));
    }

    #[test]
    fn options_under_a_folder_differ_only_in_binary_files() {
        let args = Args::try_parse_from(["minigrep", "-rvc", "foo", "a"]).unwrap();
        let under_a_folder = args.search_options_under_a_folder();
        assert!(matches!(under_a_folder.output, Output::Count));
        assert!(under_a_folder.invert);

        let args = Args::try_parse_from(["minigrep", "-rlq", "--binary", "foo"]).unwrap();
        let under_a_folder = args.search_options_under_a_folder();
        assert!(matches!(under_a_folder.output, Output::Quiet));
        assert!(!under_a_folder.invert);
    }

    #[test]
    fn include_and_exclude_are_empty_unless_given() {
        let args = Args::try_parse_from(["minigrep", "-r", "foo", "a"]).unwrap();
        assert!(args.walk_options().include.is_empty());
        assert!(args.walk_options().exclude.is_empty());
    }

    #[test]
    fn include_and_exclude_keep_every_glob_they_are_given() {
        let argv = [
            "minigrep",
            "-r",
            "--include",
            "*.rs",
            "--exclude=*.lock",
            "foo",
            "--include=*.toml",
            "a",
            "--exclude",
            "test_*",
            "--include",
            "*.rs",
        ];
        let args = Args::try_parse_from(argv).unwrap();
        assert_eq!(args.walk_options().include, ["*.rs", "*.toml", "*.rs"]);
        assert_eq!(args.walk_options().exclude, ["*.lock", "test_*"]);
        assert_eq!(args.patterns(), ["foo"]);
        assert_eq!(args.files(), [PathBuf::from("a")]);
    }

    #[test]
    fn include_and_exclude_take_a_glob_that_starts_with_a_dash_after_an_equals_sign() {
        let args = Args::try_parse_from(["minigrep", "--exclude=-x*", "--include=-*", "foo"]);
        let args = args.unwrap();
        assert_eq!(args.walk_options().include, ["-*"]);
        assert_eq!(args.walk_options().exclude, ["-x*"]);
    }

    #[test]
    fn recursive_leaves_the_pattern_and_the_files_as_they_are() {
        let args = Args::try_parse_from(["minigrep", "-r", "foo"]).unwrap();
        assert_eq!(args.patterns(), ["foo"]);
        assert!(args.files().is_empty());

        let args = Args::try_parse_from(["minigrep", "foo", "a", "-r", "-", "b"]).unwrap();
        assert!(args.recursive);
        assert_eq!(args.files(), ["a", "-", "b"].map(PathBuf::from));

        let args = Args::try_parse_from(["minigrep", "-re", "foo", "a"]).unwrap();
        assert!(args.recursive);
        assert_eq!(args.patterns(), ["foo"]);
        assert_eq!(args.files(), [PathBuf::from("a")]);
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
            "-i", "-n", "-c", "-v", "-l", "-q", "-F", "-r", "-i", "-nn", "-cc", "-vv", "-ll",
            "-qq", "-FF", "-rr",
        ];
        let argv = ["minigrep"].iter().chain(&flags).chain(&["foo", "a.txt"]);
        let args = Args::try_parse_from(argv).unwrap();
        assert!(args.count);
        assert!(args.files_with_matches);
        assert!(args.quiet);
        assert!(args.invert_match);
        assert!(args.ignore_case);
        assert!(args.line_number);
        assert!(args.fixed_strings);
        assert!(args.recursive);
    }

    #[test]
    fn wrong_usage_is_one_line_that_points_at_help() {
        let cases: &[(&[&str], &str)] = &[
            (&[], "missing argument <PATTERN>"),
            (&["-n"], "missing argument <PATTERN>"),
            (&["-x", "foo", "a.txt"], "unexpected argument '-x' found"),
            (
                &["-e"],
                "a value is required for '--regexp <PATTERN>' but none was supplied",
            ),
            (
                &["-e", "foo", "a.txt", "-e"],
                "a value is required for '--regexp <PATTERN>' but none was supplied",
            ),
            (
                &["--include", "foo", "a.txt", "--exclude"],
                "a value is required for '--exclude <GLOB>' but none was supplied",
            ),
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
