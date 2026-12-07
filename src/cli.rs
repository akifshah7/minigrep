//! Command-line arguments, and turning them into the plain option structs the other modules take.

use std::ffi::{OsStr, OsString};
use std::num::IntErrorKind;
use std::path::{Path, PathBuf};

use clap::builder::{OsStringValueParser, TypedValueParser};
use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::{ArgAction, Command, CommandFactory, Parser, ValueEnum};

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

    /// Print the NUM lines after each selected line too. A line of `--`
    /// comes between two groups of lines that are not next to each other
    #[arg(
        short = 'A',
        long,
        value_name = "NUM",
        value_parser = context_length,
        allow_negative_numbers = true
    )]
    after_context: Option<usize>,

    /// Print the NUM lines before each selected line too
    #[arg(
        short = 'B',
        long,
        value_name = "NUM",
        value_parser = context_length,
        allow_negative_numbers = true
    )]
    before_context: Option<usize>,

    /// With `-r`, search the binary files found under a folder too, and
    /// report the ones that match as `binary file matches`. One that is
    /// given as a file is always searched
    #[arg(long)]
    pub binary: bool,

    /// Colour the output: the parts that match, file names, line numbers and
    /// separators. `auto` colours when standard output is a terminal, and
    /// not when `NO_COLOR` is set or `TERM` is `dumb`. `--color` alone is
    /// `auto`
    // The value needs its `=`, so that `--color PATTERN` leaves the pattern
    // alone.
    #[arg(
        long,
        visible_alias = "colour",
        value_name = "WHEN",
        value_enum,
        default_value_t = Color::Auto,
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "auto"
    )]
    color: Color,

    /// Print only the number of selected lines in each file
    #[arg(short = 'c', long)]
    pub count: bool,

    /// Print the NUM lines before and the NUM lines after each selected line
    /// too. `-A` and `-B` win over it, each for its own side. `-NUM` is
    /// short for it, as in `-2`
    #[arg(
        short = 'C',
        long,
        value_name = "NUM",
        value_parser = context_length,
        allow_negative_numbers = true
    )]
    context: Option<usize>,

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

    /// With `-r`, search the files under a folder on NUM threads in all, 256
    /// at most. With `-j 1` they are searched one after another. The output
    /// is the same for every NUM. Without it, or with a NUM of 0, there is
    /// a thread for each core
    #[arg(
        short = 'j',
        long,
        value_name = "NUM",
        value_parser = thread_count,
        allow_negative_numbers = true
    )]
    threads: Option<usize>,

    /// Print only the names of the files that have a selected line
    #[arg(short = 'l', long)]
    pub files_with_matches: bool,

    /// Stop reading each file after NUM selected lines. The lines that `-A`
    /// asks for after the last of them are still printed. With a NUM of 0
    /// nothing is read
    #[arg(
        short = 'm',
        long,
        value_name = "NUM",
        value_parser = max_count,
        allow_negative_numbers = true
    )]
    max_count: Option<u64>,

    /// Print the line number before each line
    #[arg(short = 'n', long)]
    pub line_number: bool,

    /// With `-r`, search the files and folders that git ignores too: the
    /// ones that a `.gitignore` file, `.git/info/exclude` or git's global
    /// excludes file says to ignore, and the ones a `.ignore` file names.
    /// One that is given as a file is always searched
    #[arg(long)]
    pub no_ignore: bool,

    /// Print only the parts of each line that match, each on a line of its
    /// own. With `-v` the selected lines have none, so nothing is printed
    #[arg(short = 'o', long)]
    pub only_matching: bool,

    /// Print nothing; only set the exit code
    #[arg(short = 'q', long, visible_alias = "silent")]
    pub quiet: bool,

    /// Search the files under each folder given, in file-name order, and
    /// under the working directory when no file is given. Hidden files and
    /// folders, binary files and what git ignores are left out, and symlinks
    /// found in a folder are not followed
    #[arg(short = 'r', long)]
    pub recursive: bool,

    /// Select the lines that do not match
    #[arg(short = 'v', long)]
    pub invert_match: bool,

    /// Match whole words only: a match counts where no letter, digit or
    /// underscore comes right before it or right after it
    #[arg(short = 'w', long)]
    pub word_regexp: bool,

    /// Match whole lines only: a line is selected when the pattern matches
    /// all of it, from its first character to its last. `-w` adds nothing
    /// to this
    #[arg(short = 'x', long)]
    pub line_regexp: bool,
}

/// The values of `--color`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum Color {
    Auto,
    Always,
    Never,
}

impl Args {
    /// Parses the command line. `--help` prints the help and exits here, as
    /// `Parser::parse` does. Wrong usage comes back as a one-line message.
    pub fn from_command_line() -> Result<Args, String> {
        Args::try_parse_arguments(std::env::args_os()).map_err(|err| {
            if !err.use_stderr() {
                err.exit();
            }
            usage_error(&err)
        })
    }

    /// Parses `arguments`, the first of which is the name of the program.
    /// This is clap's `try_parse_from` with two things of grep's that clap
    /// has no way to declare: `-NUM`, and a `=` right after a short option
    /// that is part of its value.
    fn try_parse_arguments<I>(arguments: I) -> Result<Args, clap::Error>
    where
        I: IntoIterator,
        I::Item: Into<OsString>,
    {
        let arguments = arguments.into_iter().map(Into::into);
        Args::try_parse_from(spell_out(arguments, &Args::command()))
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
            word_regexp: self.word_regexp,
            line_regexp: self.line_regexp,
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
            // As in grep, `-A` and `-B` win over `-C`, in any order.
            context: search::Context {
                before: self.before_context.or(self.context).unwrap_or(0),
                after: self.after_context.or(self.context).unwrap_or(0),
            },
            max_count: self.max_count.unwrap_or(u64::MAX),
        }
    }

    /// Whether no line can be selected, whatever the inputs hold: with
    /// `-m 0`. As in grep, the run then ends before any input is opened.
    pub fn selects_nothing(&self) -> bool {
        self.max_count == Some(0)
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
            ignore_rules: !self.no_ignore,
            include: self.include.clone(),
            exclude: self.exclude.clone(),
        }
    }

    /// How many threads `-j` asks for in all, counting the one the run
    /// starts on: 1 or more. `None` leaves the number to the machine.
    pub fn threads(&self) -> Option<usize> {
        self.threads.filter(|&threads| threads > 0)
    }

    pub fn coloring(&self) -> printer::Coloring {
        match self.color {
            Color::Auto => printer::Coloring::Auto,
            Color::Always => printer::Coloring::Always,
            Color::Never => printer::Coloring::Never,
        }
    }

    pub fn printer_options(&self) -> printer::Options {
        printer::Options {
            // As in grep, this goes by how many files were named, not by how
            // many of them could be read. `main.rs` turns it on for a folder,
            // which only the file system can tell from a file.
            file_name: self.files().len() > 1,
            line_number: self.line_number,
            // As in grep, this goes by whether context was asked for, also
            // when it was for 0 lines.
            group_separator: self.after_context.is_some()
                || self.before_context.is_some()
                || self.context.is_some(),
            only_matching: self.only_matching,
        }
    }
}

/// Gives the arguments written so that clap reads them as grep does.
/// Two things are written another way, and everything else is left as it
/// is.
///
/// Every `-NUM`, grep's short form of `-C NUM`, is written as
/// `--context=NUM`. As in grep, the digits can stand among other short
/// options, as in `-2n` and `-n2`. Digits in a row are one number, and
/// digits that something stands between are two, of which the last counts
/// as with any repeated flag. A `-2` that is the value of an option, as in
/// `-e -2`, or that comes after `--`, is left alone.
///
/// A `=` right after a short option that takes a value is written twice,
/// as in `-e==foo` for `-e=foo`. As in grep it is the first character of
/// the value: `-e=foo` searches for `=foo`, and `-A=1` is wrong usage for
/// `=1` being no number. clap takes one `=` after a short option as a
/// separator and drops it.
fn spell_out(arguments: impl Iterator<Item = OsString>, command: &Command) -> Vec<OsString> {
    // The options that take the argument after them as their value, or the
    // rest of their own. An option whose value has to follow a `=` takes
    // neither.
    let mut shorts: Vec<char> = Vec::new();
    let mut longs: Vec<&str> = Vec::new();
    for arg in command.get_arguments() {
        let takes_value = arg.get_action().takes_values() && !arg.is_require_equals_set();
        if takes_value && !arg.is_positional() {
            shorts.extend(arg.get_short());
            shorts.extend(arg.get_all_short_aliases().unwrap_or_default());
            longs.extend(arg.get_long());
            longs.extend(arg.get_all_aliases().unwrap_or_default());
        }
    }

    let mut spelt_out = Vec::new();
    let mut is_value = false;
    let mut options_ended = false;
    for (index, argument) in arguments.enumerate() {
        let was_value = std::mem::take(&mut is_value);
        let may_be_options = index > 0 && !was_value && !options_ended;
        let argument = match value_equals(&argument, &shorts) {
            Some(equals) if may_be_options => with_equals_at(argument, equals),
            _ => argument,
        };
        // An argument that is not valid UTF-8 holds a file name or a
        // pattern. It is passed on whole, also if digits come before it in
        // a group of short options.
        let text = match argument.to_str() {
            Some(text) if may_be_options => text,
            _ => {
                spelt_out.push(argument);
                continue;
            }
        };
        if let Some(long) = text.strip_prefix("--") {
            options_ended = long.is_empty();
            is_value = longs.contains(&long);
            spelt_out.push(argument);
            continue;
        }
        let Some(group) = text.strip_prefix('-') else {
            spelt_out.push(argument);
            continue;
        };
        // The group without its digits, which are spelt out before it so
        // that an option at its end is still followed by its value.
        let mut others = String::new();
        let mut rest = group;
        while let Some(option) = rest.chars().next() {
            if option.is_ascii_digit() {
                let after = rest.trim_start_matches(|c: char| c.is_ascii_digit());
                let digits = &rest[..rest.len() - after.len()];
                spelt_out.push(format!("--context={digits}").into());
                rest = after;
            } else if shorts.contains(&option) {
                // What is left of the group is the value, or else the next
                // argument is.
                is_value = rest.len() == option.len_utf8();
                others.push_str(rest);
                break;
            } else {
                others.push(option);
                rest = &rest[option.len_utf8()..];
            }
        }
        if others.len() == group.len() {
            spelt_out.push(argument);
        } else if !others.is_empty() {
            spelt_out.push(format!("-{others}").into());
        }
    }
    spelt_out
}

/// Where the `=` is that a value starts with in `argument`, if `argument`
/// is a group of short options with such a value: the 2 in `-e=foo`, and
/// the 4 in `-2ne=foo`. `shorts` are the short options that take a value.
/// What comes after the first of them in a group is its value, as the
/// `e=1` of `-Ae=1` is.
///
/// A pattern can be any bytes, so the argument is looked at up to where it
/// stops being valid UTF-8.
fn value_equals(argument: &OsStr, shorts: &[char]) -> Option<usize> {
    let bytes = argument.as_encoded_bytes();
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => text,
        Err(err) => std::str::from_utf8(&bytes[..err.valid_up_to()]).ok()?,
    };
    // A long option has a second `-`, and its `=` is a separator.
    let group = text.strip_prefix('-').filter(|group| !group.starts_with('-'))?;
    let (at, option) = group.char_indices().find(|(_, option)| shorts.contains(option))?;
    let value = at + option.len_utf8();
    // The place in `argument`, which has a `-` before the group.
    group[value..].starts_with('=').then_some(1 + value)
}

/// `argument` with one more `=` at `at`, which is where it has one.
fn with_equals_at(argument: OsString, at: usize) -> OsString {
    match argument.into_string() {
        Ok(mut text) => {
            text.insert(at, '=');
            text.into()
        }
        #[cfg(unix)]
        Err(argument) => {
            use std::os::unix::ffi::OsStringExt;

            let mut bytes = argument.into_vec();
            bytes.insert(at, b'=');
            OsString::from_vec(bytes)
        }
        // Only on Unix can an argument that is not valid UTF-8 be put
        // together from bytes. Elsewhere it is left as it is.
        #[cfg(not(unix))]
        Err(argument) => argument,
    }
}

/// The value of `-m`: a number of lines. As in grep, a number below 0 is no
/// limit, and so is one too big to hold.
fn max_count(value: &str) -> Result<u64, String> {
    match value.parse::<i128>() {
        Ok(lines) if lines < 0 => Ok(u64::MAX),
        Ok(lines) => Ok(u64::try_from(lines).unwrap_or(u64::MAX)),
        Err(err) => match err.kind() {
            IntErrorKind::PosOverflow | IntErrorKind::NegOverflow => Ok(u64::MAX),
            _ => Err("not a number of lines".to_string()),
        },
    }
}

/// The value of `-A`, `-B` or `-C`: a number of lines. As in grep, a number
/// too big to hold stands for every line there is.
fn context_length(value: &str) -> Result<usize, String> {
    match value.parse::<usize>() {
        Ok(lines) => Ok(lines),
        Err(err) if *err.kind() == IntErrorKind::PosOverflow => Ok(usize::MAX),
        Err(_) => Err("not a number of lines".to_string()),
    }
}

/// The most threads that `-j` can ask for. Each thread that searches has a
/// matcher of its own and holds the output of files that wait for their
/// turn, so a number without a bound could use up the memory.
const MOST_THREADS: usize = 256;

/// The value of `-j`: a number of threads. A number above the most there
/// can be stands for that many.
fn thread_count(value: &str) -> Result<usize, String> {
    match value.parse::<usize>() {
        Ok(threads) => Ok(threads.min(MOST_THREADS)),
        Err(err) if *err.kind() == IntErrorKind::PosOverflow => Ok(MOST_THREADS),
        Err(_) => Err("not a number of threads".to_string()),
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
        assert!(!args.matcher_options().word_regexp);
        assert!(!args.matcher_options().line_regexp);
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
    fn word_regexp_reaches_the_matcher_options() {
        for flags in [&["-w"][..], &["--word-regexp"], &["-wi"], &["-vwn"], &["-w", "-w"]] {
            let argv = ["minigrep"].iter().chain(flags).chain(&["foo", "a.txt"]);
            let args = Args::try_parse_from(argv).unwrap();
            assert!(args.matcher_options().word_regexp, "{flags:?}");
            assert_eq!(args.patterns(), ["foo"], "{flags:?}");
            assert_eq!(args.files(), [PathBuf::from("a.txt")], "{flags:?}");
        }
    }

    #[test]
    fn line_regexp_reaches_the_matcher_options() {
        for flags in [&["-x"][..], &["--line-regexp"], &["-xi"], &["-vxn"], &["-x", "-x"]] {
            let argv = ["minigrep"].iter().chain(flags).chain(&["foo", "a.txt"]);
            let args = Args::try_parse_from(argv).unwrap();
            assert!(args.matcher_options().line_regexp, "{flags:?}");
            assert!(!args.matcher_options().word_regexp, "{flags:?}");
            assert_eq!(args.patterns(), ["foo"], "{flags:?}");
            assert_eq!(args.files(), [PathBuf::from("a.txt")], "{flags:?}");
        }
        // With `-w` both reach the matcher, which goes by `-x`.
        let args = Args::try_parse_from(["minigrep", "-wx", "foo"]).unwrap();
        assert!(args.matcher_options().line_regexp && args.matcher_options().word_regexp);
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
    fn equals_sign_right_after_e_is_the_first_character_of_the_pattern() {
        // (arguments, patterns, files)
        let cases: &[(&[&str], &[&str], &[&str])] = &[
            (&["-e=foo", "a.txt"], &["=foo"], &["a.txt"]),
            (&["-e=", "a.txt"], &["="], &["a.txt"]),
            (&["-e==foo", "a.txt"], &["==foo"], &["a.txt"]),
            (&["-ie=foo", "a.txt"], &["=foo"], &["a.txt"]),
            (&["-2e=foo", "a.txt"], &["=foo"], &["a.txt"]),
            (&["-e=foo", "a.txt", "-e=bar"], &["=foo", "=bar"], &["a.txt"]),
            // A `=` that is not right after it was part of the pattern
            // all along.
            (&["-e", "=foo", "a.txt"], &["=foo"], &["a.txt"]),
            (&["-efoo=bar", "a.txt"], &["foo=bar"], &["a.txt"]),
            // After the long option one `=` is a separator, as in grep.
            (&["--regexp=foo", "a.txt"], &["foo"], &["a.txt"]),
            (&["--regexp==foo", "a.txt"], &["=foo"], &["a.txt"]),
            (&["--regexp", "=foo", "a.txt"], &["=foo"], &["a.txt"]),
            // A value or a file that looks like `-e=foo` is left as it is.
            (&["-e", "-e=foo", "a.txt"], &["-e=foo"], &["a.txt"]),
            (&["-e", "foo", "--", "-e=foo"], &["foo"], &["-e=foo"]),
        ];
        for &(argv, patterns, files) in cases {
            let args = Args::try_parse_arguments(["minigrep"].iter().chain(argv)).unwrap();
            assert_eq!(args.patterns(), patterns, "{argv:?}");
            assert_eq!(args.files(), files.iter().map(Path::new).collect::<Vec<_>>(), "{argv:?}");
        }
    }

    #[test]
    fn equals_sign_right_after_a_short_option_is_written_twice_for_clap() {
        // (arguments, spelt out)
        let cases: &[(&[&str], &[&str])] = &[
            (&["-e=foo"], &["-e==foo"]),
            (&["-e="], &["-e=="]),
            (&["-e==foo"], &["-e===foo"]),
            (&["-ie=foo"], &["-ie==foo"]),
            (&["-2ie=foo", "-3"], &["--context=2", "-ie==foo", "--context=3"]),
            (&["-A=1", "foo"], &["-A==1", "foo"]),
            (&["-nB=1", "foo"], &["-nB==1", "foo"]),
            (&["-2C=1", "foo"], &["--context=2", "-C==1", "foo"]),
            (&["-m=1", "foo"], &["-m==1", "foo"]),
            (&["-j=2", "foo"], &["-j==2", "foo"]),
        ];
        for &(arguments, expected) in cases {
            assert_eq!(spelt_out(arguments), expected, "{arguments:?}");
        }
        // Only where clap would drop it.
        let left_alone: [&[&str]; 12] = [
            &["-e", "=foo"],
            &["-efoo=bar"],
            &["-e", "-e=foo"],
            &["foo", "--", "-e=foo"],
            &["--regexp=foo"],
            &["--regexp==foo"],
            &["--include=*.c", "--exclude=e=x", "foo"],
            &["--e=foo"],
            &["--context=1", "--max-count=1", "--threads=1", "foo"],
            &["-A", "=1", "foo"],
            &["-A1=", "foo"],
            // The `e` is in the value of another option.
            &["-Ae=1", "foo"],
        ];
        for arguments in left_alone {
            assert_eq!(spelt_out(arguments), arguments, "{arguments:?}");
        }
    }

    #[test]
    #[cfg(unix)]
    fn equals_sign_right_after_e_is_kept_before_a_pattern_that_is_not_utf8() {
        use std::os::unix::ffi::OsStringExt;

        let bytes = |bytes: &[u8]| OsString::from_vec(bytes.to_vec());
        let arguments = [OsString::from("minigrep"), bytes(b"-Fe=\xff"), bytes(b"-e\xff=")];
        let spelt_out = spell_out(arguments.iter().cloned(), &Args::command());
        assert_eq!(spelt_out, [arguments[0].clone(), bytes(b"-Fe==\xff"), bytes(b"-e\xff=")]);

        let args = Args::try_parse_arguments(arguments).unwrap();
        assert_eq!(args.patterns(), [bytes(b"=\xff"), bytes(b"\xff=")]);
    }

    #[test]
    fn equals_sign_right_after_a_short_option_is_no_part_of_a_number() {
        // (arguments, flag as the message has it, value, what it is no
        // number of)
        let cases: &[(&[&str], &str, &str, &str)] = &[
            (&["-A=1"], "--after-context", "=1", "lines"),
            (&["-B=1"], "--before-context", "=1", "lines"),
            (&["-C=1"], "--context", "=1", "lines"),
            (&["-nC=1"], "--context", "=1", "lines"),
            (&["-2A=1"], "--after-context", "=1", "lines"),
            (&["-A="], "--after-context", "=", "lines"),
            (&["-A==1"], "--after-context", "==1", "lines"),
            (&["-m=1"], "--max-count", "=1", "lines"),
            (&["-cm=1"], "--max-count", "=1", "lines"),
            (&["-j=2"], "--threads", "=2", "threads"),
        ];
        for &(flags, flag, value, what) in cases {
            let argv = ["minigrep"].iter().chain(flags).chain(&["foo", "a.txt"]);
            let err = Args::try_parse_arguments(argv).unwrap_err();
            assert!(err.use_stderr(), "{flags:?}");
            let problem =
                format!("invalid value '{value}' for '{flag} <NUM>': not a number of {what}");
            assert_eq!(
                usage_error(&err),
                format!("{problem}; try 'minigrep --help'"),
                "{flags:?}"
            );
        }
        // After a long option the `=` is a separator, as in grep.
        let argv = ["minigrep", "--after-context=1", "--max-count=2", "--threads=3", "foo"];
        let args = Args::try_parse_arguments(argv).unwrap();
        assert_eq!(args.search_options().context.after, 1);
        assert_eq!(args.search_options().max_count, 2);
        assert_eq!(args.threads(), Some(3));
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
    fn ignore_rules_are_gone_by_unless_no_ignore_is_given() {
        let args = Args::try_parse_from(["minigrep", "-r", "foo"]).unwrap();
        assert!(args.walk_options().ignore_rules);

        let args = Args::try_parse_from(["minigrep", "-r", "--no-ignore", "foo"]).unwrap();
        assert!(!args.walk_options().ignore_rules);
        assert!(args.walk_options().recursive);
        assert!(!args.walk_options().hidden);

        let argv = ["minigrep", "foo", "a", "--no-ignore", "--no-ignore", "--hidden"];
        let args = Args::try_parse_from(argv).unwrap();
        assert!(!args.walk_options().ignore_rules);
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

    /// The lines of context before and after, and whether groups are
    /// separated.
    fn context(flags: &[&str]) -> (usize, usize, bool) {
        let argv = ["minigrep"].iter().chain(flags).chain(&["foo", "a.txt"]);
        let args = Args::try_parse_from(argv).unwrap();
        assert_eq!(args.patterns(), ["foo"], "{flags:?}");
        assert_eq!(args.files(), [PathBuf::from("a.txt")], "{flags:?}");
        let context = args.search_options().context;
        let under_a_folder = args.search_options_under_a_folder().context;
        assert_eq!(under_a_folder.before, context.before, "{flags:?}");
        assert_eq!(under_a_folder.after, context.after, "{flags:?}");
        let group_separator = args.printer_options().group_separator;
        (context.before, context.after, group_separator)
    }

    #[test]
    fn context_is_off_unless_asked_for() {
        assert_eq!(context(&[]), (0, 0, false));
        assert_eq!(context(&["-n", "-v"]), (0, 0, false));
    }

    #[test]
    fn context_flags_can_be_written_in_every_way_an_option_with_a_value_can() {
        // (flags, before, after)
        let cases: &[(&[&str], usize, usize)] = &[
            (&["-A", "2"], 0, 2),
            (&["-A2"], 0, 2),
            (&["--after-context", "2"], 0, 2),
            (&["--after-context=2"], 0, 2),
            (&["-B", "3"], 3, 0),
            (&["-B3"], 3, 0),
            (&["--before-context", "3"], 3, 0),
            (&["--before-context=3"], 3, 0),
            (&["-C", "4"], 4, 4),
            (&["-C4"], 4, 4),
            (&["--context", "4"], 4, 4),
            (&["--context=4"], 4, 4),
            (&["-nA2"], 0, 2),
            (&["-A", "2", "-B", "3"], 3, 2),
            (&["-A", "+2"], 0, 2),
            (&["-B", "010"], 10, 0),
        ];
        for &(flags, before, after) in cases {
            assert_eq!(context(flags), (before, after, true), "{flags:?}");
        }
    }

    #[test]
    fn after_and_before_context_win_over_context_in_any_order() {
        // (flags, before, after)
        let cases: &[(&[&str], usize, usize)] = &[
            (&["-C", "2", "-A", "5"], 2, 5),
            (&["-A", "5", "-C", "2"], 2, 5),
            (&["-C", "2", "-B", "5"], 5, 2),
            (&["-B", "5", "-C", "2"], 5, 2),
            (&["-C", "2", "-A", "0"], 2, 0),
            (&["-B", "0", "-C", "2"], 0, 2),
            (&["-A", "1", "-C", "2", "-B", "3"], 3, 1),
        ];
        for &(flags, before, after) in cases {
            assert_eq!(context(flags), (before, after, true), "{flags:?}");
        }
    }

    /// The arguments after `-NUM` has been spelt out in them.
    fn spelt_out(arguments: &[&str]) -> Vec<String> {
        let arguments = ["minigrep"].iter().chain(arguments).map(OsString::from);
        let spelt_out = spell_out(arguments, &Args::command());
        assert_eq!(spelt_out[0], "minigrep");
        let as_text = |argument: &OsString| argument.to_str().unwrap().to_string();
        spelt_out[1..].iter().map(as_text).collect()
    }

    #[test]
    fn digits_among_the_short_options_are_spelt_out_as_context() {
        // (arguments, spelt out)
        let cases: &[(&[&str], &[&str])] = &[
            (&["-2", "foo"], &["--context=2", "foo"]),
            (&["-12", "foo"], &["--context=12", "foo"]),
            (&["-0", "foo"], &["--context=0", "foo"]),
            (&["-002", "foo"], &["--context=002", "foo"]),
            (&["foo", "a.txt", "-3"], &["foo", "a.txt", "--context=3"]),
            // Among other short options, before them and after.
            (&["-2n", "foo"], &["--context=2", "-n", "foo"]),
            (&["-n2", "foo"], &["--context=2", "-n", "foo"]),
            (&["-i2nv", "foo"], &["--context=2", "-inv", "foo"]),
            // Digits that something stands between are two numbers.
            (&["-1n2", "foo"], &["--context=1", "--context=2", "-n", "foo"]),
            (&["-1", "-2", "foo"], &["--context=1", "--context=2", "foo"]),
            // An option that takes a value keeps it right behind it.
            (&["-2e", "foo"], &["--context=2", "-e", "foo"]),
            (&["-2efoo"], &["--context=2", "-efoo"]),
            (&["-2ne", "-3", "a.txt"], &["--context=2", "-ne", "-3", "a.txt"]),
            (&["-1m1", "foo"], &["--context=1", "-m1", "foo"]),
            (&["-2C3", "foo"], &["--context=2", "-C3", "foo"]),
        ];
        for &(arguments, expected) in cases {
            assert_eq!(spelt_out(arguments), expected, "{arguments:?}");
        }
    }

    #[test]
    fn digits_that_are_a_value_or_come_after_two_dashes_are_left_alone() {
        let cases: [&[&str]; 26] = [
            &["foo", "a.txt"],
            &["-n", "foo", "-"],
            &["-e", "-2", "a.txt"],
            &["-e2", "a.txt"],
            &["-ne", "-2"],
            &["--regexp", "-2", "a.txt"],
            &["--regexp=-2", "a.txt"],
            &["-A", "2", "foo"],
            &["-A2", "foo"],
            &["-nA2", "foo"],
            &["-A", "-2", "foo"],
            &["-B", "-2", "-C", "-3", "foo"],
            &["--after-context", "-2", "foo"],
            &["--context", "-2", "foo"],
            &["--context=2", "foo"],
            &["-m", "-1", "foo"],
            &["-m11", "foo"],
            &["--max-count", "-1", "foo"],
            &["-j1", "foo"],
            &["-rj2", "foo"],
            &["-j", "-2", "foo"],
            &["--threads", "-2", "foo"],
            &["--include", "-2", "--exclude", "-3", "foo"],
            &["--", "-2", "a.txt"],
            &["foo", "--", "-2", "-3n"],
            &["--color=always", "foo", "2", "a-2"],
        ];
        for arguments in cases {
            assert_eq!(spelt_out(arguments), arguments, "{arguments:?}");
        }
    }

    #[test]
    fn digits_after_an_option_with_no_value_of_its_own_are_spelt_out() {
        // `--color` takes a value only after `=`, and the others none.
        assert_eq!(spelt_out(&["--color", "-2", "foo"]), ["--color", "--context=2", "foo"]);
        assert_eq!(spelt_out(&["--hidden", "-2", "foo"]), ["--hidden", "--context=2", "foo"]);
        assert_eq!(spelt_out(&["-n", "-2", "foo"]), ["-n", "--context=2", "foo"]);
        // The value of an option is one argument, and the next is looked at
        // again.
        assert_eq!(spelt_out(&["-e", "-2", "-3"]), ["-e", "-2", "--context=3"]);
        assert_eq!(spelt_out(&["-m", "1", "-3"]), ["-m", "1", "--context=3"]);
    }

    #[test]
    #[cfg(unix)]
    fn argument_that_is_not_utf8_is_left_alone() {
        use std::os::unix::ffi::OsStringExt;

        let arguments = [
            OsString::from("minigrep"),
            OsString::from("-F2"),
            OsString::from_vec(b"-2e\xff".to_vec()),
            OsString::from_vec(b"\xff-2".to_vec()),
        ];
        let spelt_out = spell_out(arguments.iter().cloned(), &Args::command());
        let expected = [
            arguments[0].clone(),
            OsString::from("--context=2"),
            OsString::from("-F"),
            arguments[2].clone(),
            arguments[3].clone(),
        ];
        assert_eq!(spelt_out, expected);
    }

    /// The lines of context before and after, with `-NUM` taken in.
    fn context_with_shorthand(arguments: &[&str]) -> (usize, usize) {
        let args = Args::try_parse_arguments(["minigrep"].iter().chain(arguments)).unwrap();
        let context = args.search_options().context;
        assert!(args.printer_options().group_separator, "{arguments:?}");
        (context.before, context.after)
    }

    #[test]
    fn a_number_as_a_short_option_is_context() {
        // (arguments, before, after)
        let cases: &[(&[&str], usize, usize)] = &[
            (&["-2", "foo", "a.txt"], 2, 2),
            (&["-12", "foo", "a.txt"], 12, 12),
            (&["-0", "foo", "a.txt"], 0, 0),
            (&["-002", "foo", "a.txt"], 2, 2),
            (&["foo", "-2", "a.txt"], 2, 2),
            (&["foo", "a.txt", "-2"], 2, 2),
            (&["-e", "foo", "-2", "a.txt"], 2, 2),
            (&["-2n", "foo", "a.txt"], 2, 2),
            (&["-n2", "foo", "a.txt"], 2, 2),
            // The last one counts, as with `-C`, whichever of the two it is.
            (&["-1n2", "foo", "a.txt"], 2, 2),
            (&["-1", "-2", "foo", "a.txt"], 2, 2),
            (&["-C", "3", "-2", "foo", "a.txt"], 2, 2),
            (&["-2", "-C", "3", "foo", "a.txt"], 3, 3),
            (&["--context=1", "-3", "foo", "a.txt"], 3, 3),
            // `-A` and `-B` win over it in any order, as over `-C`.
            (&["-2", "-A", "0", "foo", "a.txt"], 2, 0),
            (&["-A", "0", "-2", "foo", "a.txt"], 2, 0),
            (&["-B", "5", "-2", "foo", "a.txt"], 5, 2),
            // Too big to hold, it is every line there is, as with `-C`.
            (&["-99999999999999999999999999", "foo", "a.txt"], usize::MAX, usize::MAX),
        ];
        for &(arguments, before, after) in cases {
            assert_eq!(context_with_shorthand(arguments), (before, after), "{arguments:?}");
        }
    }

    #[test]
    fn a_number_as_a_short_option_leaves_the_other_arguments_as_they_are() {
        let args = Args::try_parse_arguments(["minigrep", "-2n", "foo", "a.txt", "b.txt"]).unwrap();
        assert_eq!(args.patterns(), ["foo"]);
        assert_eq!(args.files(), ["a.txt", "b.txt"].map(PathBuf::from));
        assert!(args.line_number);

        let args = Args::try_parse_arguments(["minigrep", "-1m3", "foo"]).unwrap();
        assert_eq!(args.search_options().max_count, 3);
        assert_eq!(args.search_options().context.before, 1);

        let args = Args::try_parse_arguments(["minigrep", "-2efoo", "-3e", "bar", "a.txt"]);
        let args = args.unwrap();
        assert_eq!(args.patterns(), ["foo", "bar"]);
        assert_eq!(args.files(), [PathBuf::from("a.txt")]);
        assert_eq!(args.search_options().context.after, 3);
    }

    #[test]
    fn a_number_that_is_a_pattern_or_a_file_is_not_context() {
        // (arguments, patterns, files)
        let cases: &[(&[&str], &[&str], &[&str])] = &[
            (&["-e", "-2", "a.txt"], &["-2"], &["a.txt"]),
            (&["--regexp", "-2", "a.txt"], &["-2"], &["a.txt"]),
            (&["--", "-2", "a.txt"], &["-2"], &["a.txt"]),
            (&["foo", "--", "-2"], &["foo"], &["-2"]),
            (&["-e2", "a.txt"], &["2"], &["a.txt"]),
            (&["2", "a.txt"], &["2"], &["a.txt"]),
        ];
        for &(arguments, patterns, files) in cases {
            let args = Args::try_parse_arguments(["minigrep"].iter().chain(arguments)).unwrap();
            assert_eq!(args.patterns(), patterns, "{arguments:?}");
            let files: Vec<&Path> = files.iter().map(Path::new).collect();
            assert_eq!(args.files(), files, "{arguments:?}");
            assert!(!args.printer_options().group_separator, "{arguments:?}");
        }
    }

    #[test]
    fn a_number_below_0_is_still_no_value_for_a_context_flag() {
        let err = Args::try_parse_arguments(["minigrep", "-A", "-2", "foo"]).unwrap_err();
        assert_eq!(
            usage_error(&err),
            "invalid value '-2' for '--after-context <NUM>': not a number of lines; \
             try 'minigrep --help'"
        );
        // With the number as context, the pattern is what is missing.
        let err = Args::try_parse_arguments(["minigrep", "-2"]).unwrap_err();
        assert_eq!(usage_error(&err), "missing argument <PATTERN>; try 'minigrep --help'");
    }

    #[test]
    fn context_of_no_lines_still_separates_the_groups() {
        for flags in [&["-A", "0"][..], &["-B", "0"], &["-C", "0"]] {
            assert_eq!(context(flags), (0, 0, true), "{flags:?}");
        }
    }

    #[test]
    fn the_last_of_a_repeated_context_flag_counts() {
        assert_eq!(context(&["-A", "1", "-A", "3"]), (0, 3, true));
        assert_eq!(context(&["-B", "3", "-B", "1"]), (1, 0, true));
        assert_eq!(context(&["-C", "3", "-C", "1"]), (1, 1, true));
    }

    #[test]
    fn context_too_big_to_hold_is_every_line_there_is() {
        let huge = "99999999999999999999999999";
        assert_eq!(context(&["-A", huge]), (0, usize::MAX, true));
        assert_eq!(context(&["-C", huge]), (usize::MAX, usize::MAX, true));
    }

    #[test]
    fn context_that_is_not_a_number_of_lines_is_wrong_usage() {
        // (arguments, flag as the message has it, value)
        let cases: &[(&[&str], &str, &str)] = &[
            (&["-A", "x"], "--after-context", "x"),
            (&["-B", "1x"], "--before-context", "1x"),
            (&["-C", ""], "--context", ""),
            (&["-A", "-1"], "--after-context", "-1"),
            (&["--context=-3"], "--context", "-3"),
            (&["-B", "1.5"], "--before-context", "1.5"),
            (&["-C", " 1"], "--context", " 1"),
            (&["-A", "0x1"], "--after-context", "0x1"),
            // The pattern is taken as the value.
            (&["-A"], "--after-context", "foo"),
        ];
        for &(flags, flag, value) in cases {
            let argv = ["minigrep"].iter().chain(flags).chain(&["foo", "a.txt"]);
            let err = Args::try_parse_from(argv).unwrap_err();
            assert!(err.use_stderr(), "{flags:?}");
            let problem =
                format!("invalid value '{value}' for '{flag} <NUM>': not a number of lines");
            assert_eq!(
                usage_error(&err),
                format!("{problem}; try 'minigrep --help'"),
                "{flags:?}"
            );
        }
    }

    #[test]
    fn only_matching_reaches_the_printer_options() {
        let args = Args::try_parse_from(["minigrep", "foo", "a.txt"]).unwrap();
        assert!(!args.printer_options().only_matching);
        for flags in [&["-o"][..], &["--only-matching"], &["-on"], &["-vo"], &["-o", "-o"]] {
            let argv = ["minigrep"].iter().chain(flags).chain(&["foo", "a.txt"]);
            let args = Args::try_parse_from(argv).unwrap();
            assert!(args.printer_options().only_matching, "{flags:?}");
            assert!(matches!(args.search_options().output, Output::Lines), "{flags:?}");
            assert_eq!(args.patterns(), ["foo"], "{flags:?}");
            assert_eq!(args.files(), [PathBuf::from("a.txt")], "{flags:?}");
        }
    }

    #[test]
    fn only_matching_leaves_the_context_flags_as_they_are() {
        assert_eq!(context(&["-o"]), (0, 0, false));
        assert_eq!(context(&["-o", "-C", "2"]), (2, 2, true));
        assert_eq!(context(&["-A", "1", "-o"]), (0, 1, true));
    }

    /// The limit that `-m` sets on the selected lines of an input.
    fn max_count_of(flags: &[&str]) -> u64 {
        let argv = ["minigrep"].iter().chain(flags).chain(&["foo", "a.txt"]);
        let args = Args::try_parse_from(argv).unwrap();
        assert_eq!(args.patterns(), ["foo"], "{flags:?}");
        assert_eq!(args.files(), [PathBuf::from("a.txt")], "{flags:?}");
        let max_count = args.search_options().max_count;
        let under_a_folder = args.search_options_under_a_folder().max_count;
        assert_eq!(under_a_folder, max_count, "{flags:?}");
        assert_eq!(args.selects_nothing(), max_count == 0, "{flags:?}");
        max_count
    }

    #[test]
    fn max_count_is_no_limit_unless_asked_for() {
        assert_eq!(max_count_of(&[]), u64::MAX);
        assert_eq!(max_count_of(&["-c", "-A", "2"]), u64::MAX);
    }

    #[test]
    fn max_count_can_be_written_in_every_way_an_option_with_a_value_can() {
        let cases: [&[&str]; 8] = [
            &["-m", "3"],
            &["-m3"],
            &["--max-count", "3"],
            &["--max-count=3"],
            &["-cm", "3"],
            &["-m", "+3"],
            &["-m", "03"],
            &["-m", "1", "-m", "3"],
        ];
        for flags in cases {
            assert_eq!(max_count_of(flags), 3, "{flags:?}");
        }
        assert_eq!(max_count_of(&["-m", "0"]), 0);
        assert_eq!(max_count_of(&["-m", "-0"]), 0);
        assert_eq!(max_count_of(&["-m", "18446744073709551615"]), u64::MAX);
    }

    #[test]
    fn max_count_below_0_or_too_big_to_hold_is_no_limit() {
        let cases = [
            "-1",
            "-2",
            "-99999999999999999999999999999999999999999999",
            "18446744073709551616",
            "99999999999999999999999999999999999999999999",
        ];
        for value in cases {
            assert_eq!(max_count_of(&["-m", value]), u64::MAX, "{value}");
            assert_eq!(max_count_of(&[&format!("--max-count={value}")]), u64::MAX, "{value}");
        }
        // The last one counts.
        assert_eq!(max_count_of(&["-m", "0", "-m", "-1"]), u64::MAX);
        assert_eq!(max_count_of(&["-m", "-1", "-m", "0"]), 0);
    }

    #[test]
    fn max_count_that_is_not_a_number_of_lines_is_wrong_usage() {
        for value in ["x", "1x", "", "1.5", " 1", "0x1", "1-"] {
            let argv = ["minigrep", "-m", value, "foo", "a.txt"];
            let err = Args::try_parse_from(argv).unwrap_err();
            assert!(err.use_stderr(), "{value}");
            let problem =
                format!("invalid value '{value}' for '--max-count <NUM>': not a number of lines");
            assert_eq!(
                usage_error(&err),
                format!("{problem}; try 'minigrep --help'"),
                "{value}"
            );
        }
    }

    /// The number of threads that `-j` asks for.
    fn threads_of(flags: &[&str]) -> Option<usize> {
        let argv = ["minigrep"].iter().chain(flags).chain(&["foo", "a.txt"]);
        let args = Args::try_parse_from(argv).unwrap();
        assert_eq!(args.patterns(), ["foo"], "{flags:?}");
        assert_eq!(args.files(), [PathBuf::from("a.txt")], "{flags:?}");
        args.threads()
    }

    #[test]
    fn threads_are_left_to_the_machine_unless_asked_for() {
        assert_eq!(threads_of(&[]), None);
        assert_eq!(threads_of(&["-r", "-m", "2"]), None);
        for flags in [&["-j", "0"][..], &["-j0"], &["--threads=0"], &["-j", "3", "-j", "0"]] {
            assert_eq!(threads_of(flags), None, "{flags:?}");
        }
    }

    #[test]
    fn threads_can_be_written_in_every_way_an_option_with_a_value_can() {
        let cases: [&[&str]; 9] = [
            &["-j", "3"],
            &["-j3"],
            &["--threads", "3"],
            &["--threads=3"],
            &["-rj", "3"],
            &["-rj3"],
            &["-j", "+3"],
            &["-j", "03"],
            &["-j", "1", "-j", "3"],
        ];
        for flags in cases {
            assert_eq!(threads_of(flags), Some(3), "{flags:?}");
        }
        assert_eq!(threads_of(&["-j1"]), Some(1));
        assert_eq!(threads_of(&["-j", "0", "-j", "1"]), Some(1));
        // The digits after `-j` are its value, not `-NUM`.
        let args = Args::try_parse_arguments(["minigrep", "-j2", "foo"]).unwrap();
        assert_eq!(args.threads(), Some(2));
        assert_eq!(args.search_options().context.before, 0);
    }

    #[test]
    fn threads_above_the_most_there_can_be_are_that_many() {
        assert_eq!(threads_of(&["-j", "256"]), Some(256));
        for value in ["257", "100000", "18446744073709551616", "99999999999999999999999999999"] {
            assert_eq!(threads_of(&["-j", value]), Some(MOST_THREADS), "{value}");
            assert_eq!(threads_of(&[&format!("--threads={value}")]), Some(MOST_THREADS), "{value}");
        }
    }

    #[test]
    fn threads_that_are_not_a_number_of_threads_are_wrong_usage() {
        for value in ["x", "1x", "", "1.5", "-1", "-0", " 1"] {
            let argv = ["minigrep", "-j", value, "foo", "a.txt"];
            let err = Args::try_parse_from(argv).unwrap_err();
            assert!(err.use_stderr(), "{value}");
            let problem =
                format!("invalid value '{value}' for '--threads <NUM>': not a number of threads");
            assert_eq!(
                usage_error(&err),
                format!("{problem}; try 'minigrep --help'"),
                "{value}"
            );
        }
    }

    #[test]
    fn color_is_auto_unless_asked_for_otherwise() {
        use crate::printer::Coloring;

        // (flags, coloring)
        let cases: &[(&[&str], Coloring)] = &[
            (&[], Coloring::Auto),
            (&["-n"], Coloring::Auto),
            (&["--color"], Coloring::Auto),
            (&["--color=auto"], Coloring::Auto),
            (&["--color=always"], Coloring::Always),
            (&["--color=never"], Coloring::Never),
            (&["--colour=always"], Coloring::Always),
            (&["--colour"], Coloring::Auto),
            // The last one counts.
            (&["--color=always", "--color=never"], Coloring::Never),
            (&["--color=never", "--colour=always"], Coloring::Always),
            (&["--color=always", "--color"], Coloring::Auto),
        ];
        for &(flags, coloring) in cases {
            let argv = ["minigrep"].iter().chain(flags).chain(&["foo", "a.txt"]);
            let args = Args::try_parse_from(argv).unwrap();
            assert_eq!(args.coloring(), coloring, "{flags:?}");
            assert_eq!(args.patterns(), ["foo"], "{flags:?}");
            assert_eq!(args.files(), [PathBuf::from("a.txt")], "{flags:?}");
        }
    }

    #[test]
    fn color_takes_its_value_only_after_an_equals_sign() {
        use crate::printer::Coloring;

        // The word after `--color` is the pattern, also when it is one of
        // the values.
        let args = Args::try_parse_from(["minigrep", "--color", "always", "a.txt"]).unwrap();
        assert_eq!(args.coloring(), Coloring::Auto);
        assert_eq!(args.patterns(), ["always"]);
        assert_eq!(args.files(), [PathBuf::from("a.txt")]);
    }

    #[test]
    fn color_that_is_not_one_of_the_three_is_wrong_usage() {
        for value in ["sometimes", "ALWAYS", "yes"] {
            let flag = format!("--color={value}");
            let err = Args::try_parse_from(["minigrep", &flag, "foo", "a.txt"]).unwrap_err();
            assert!(err.use_stderr(), "{value}");
            assert_eq!(
                usage_error(&err),
                format!(
                    "invalid value '{value}' for '--color[=<WHEN>]' \
                     [possible values: auto, always, never]; try 'minigrep --help'"
                ),
                "{value}"
            );
        }
        let err = Args::try_parse_from(["minigrep", "--color=", "foo", "a.txt"]).unwrap_err();
        assert_eq!(
            usage_error(&err),
            "a value is required for '--color[=<WHEN>]' but none was supplied \
             [possible values: auto, always, never]; try 'minigrep --help'"
        );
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
            "-i", "-n", "-c", "-v", "-l", "-q", "-F", "-r", "-o", "-i", "-nn", "-cc", "-vv",
            "-ll", "-qq", "-FF", "-rr", "-oo",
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
        assert!(args.only_matching);
    }

    #[test]
    fn wrong_usage_is_one_line_that_points_at_help() {
        let cases: &[(&[&str], &str)] = &[
            (&[], "missing argument <PATTERN>"),
            (&["-n"], "missing argument <PATTERN>"),
            (&["-z", "foo", "a.txt"], "unexpected argument '-z' found"),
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
                &["foo", "a.txt", "-C"],
                "a value is required for '--context <NUM>' but none was supplied",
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
