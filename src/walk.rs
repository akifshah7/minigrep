//! Turns the paths on the command line into a sorted stream of files to search.

use std::ffi::OsStr;
use std::io;
use std::iter;
use std::path::{Path, PathBuf};

use ignore::types::{Types, TypesBuilder};
use ignore::WalkBuilder;

pub struct Options {
    /// Search under a folder given as a path, and under the working directory
    /// when no path is given.
    pub recursive: bool,
    /// Search the hidden files and folders found under a folder too.
    pub hidden: bool,
    /// Leave out the files and folders found under a folder that git's
    /// ignore rules, or a `.ignore` file, say to leave out. Without it they
    /// are searched like any other.
    pub ignore_rules: bool,
    /// Globs for the names of the files to search under a folder. With none,
    /// the name of a file does not keep it from being searched.
    pub include: Vec<String>,
    /// Globs for the names of the files to leave out under a folder.
    pub exclude: Vec<String>,
}

/// A glob that cannot be used, with the flag it was given to.
#[derive(Debug, PartialEq, Eq)]
pub struct InvalidGlob {
    pub flag: &'static str,
    pub glob: String,
    pub reason: String,
}

/// One stop of the search.
pub enum Input {
    Stdin,
    /// A file to open: a path that was named on the command line, whatever it
    /// turns out to be, or a regular file found under a folder.
    File { path: PathBuf, named: bool },
    /// A folder, or something in one, that could not be looked into.
    Failed { path: PathBuf, error: io::Error },
    /// Something to say about a file that is not searched, and that is no
    /// failure: a line of an ignore file that cannot be used.
    Warning { path: PathBuf, reason: String },
}

/// What the paths on the command line stand for, and which of the files
/// under a folder are searched.
pub struct Walk {
    recursive: bool,
    hidden: bool,
    ignore_rules: bool,
    include: Option<Globs>,
    exclude: Option<Globs>,
}

impl Walk {
    /// Fails on the first glob that cannot be used, before anything is read.
    pub fn new(options: &Options) -> Result<Walk, InvalidGlob> {
        Ok(Walk {
            recursive: options.recursive,
            hidden: options.hidden,
            ignore_rules: options.ignore_rules,
            include: Globs::new("--include", &options.include)?,
            exclude: Globs::new("--exclude", &options.exclude)?,
        })
    }

    /// The inputs to search, in the order they are searched: the paths in the
    /// order given, and under a folder, in a recursive search, its regular
    /// files in file-name order. With no path it is standard input, or the
    /// working directory in a recursive search.
    ///
    /// A folder is only read when the search gets to it.
    pub fn inputs<'a>(&'a self, paths: &'a [&'a Path]) -> Box<dyn Iterator<Item = Input> + 'a> {
        if paths.is_empty() {
            return if self.recursive {
                Box::new(self.files_under(Path::new("."), true))
            } else {
                Box::new(iter::once(Input::Stdin))
            };
        }
        Box::new(paths.iter().flat_map(move |&path| -> Box<dyn Iterator<Item = Input>> {
            if is_stdin(path) {
                Box::new(iter::once(Input::Stdin))
            } else if self.recursive && path.is_dir() {
                Box::new(self.files_under(path, false))
            } else {
                let path = path.to_path_buf();
                Box::new(iter::once(Input::File { path, named: true }))
            }
        }))
    }

    /// Whether these paths make a search that is of a folder and of nothing
    /// else. As in grep, its files are then named in the output, also when
    /// there is only one of them.
    pub fn only_a_folder(&self, paths: &[&Path]) -> bool {
        self.recursive
            && match paths {
                [] => true,
                [path] => !is_stdin(path) && path.is_dir(),
                _ => false,
            }
    }

    /// The regular files under `root`, each folder's entries in the order of
    /// their names as bytes. A path is `root` as it was given with the way
    /// down to the file added, or only the way down when `root` is `implied`:
    /// the working directory, searched because no path was given. As in
    /// grep, slashes in a row at the end of `root` are one slash in the
    /// paths under it, and are left as they are where `root` itself is
    /// named, as it is when it cannot be read.
    ///
    /// A symlink is not followed and what it points at is not searched,
    /// unless it is `root` itself. Whatever else is not a regular file, such
    /// as a FIFO, is left out too: reading one could block for ever.
    ///
    /// Unless hidden files are asked for, a file or folder whose name starts
    /// with a dot is left out, and such a folder is not read. `root` is
    /// searched whatever its name is: it was asked for by name.
    ///
    /// Unless the ignore rules are turned off, a file or folder is left out
    /// as well when they say so, and such a folder is not read. The rules
    /// are those of `.gitignore` files, `.git/info/exclude` and git's global
    /// excludes file, each where git would go by it, and of `.ignore` files.
    /// They are looked for in `root`, the folders under it and the folders
    /// above it. `root` is searched whatever they say of it.
    ///
    /// The globs are tried on files only. A folder is gone into whatever its
    /// name is.
    fn files_under<'a>(&'a self, root: &Path, implied: bool) -> impl Iterator<Item = Input> + 'a {
        let given = root.to_path_buf();
        let root = with_one_slash_at_the_end(root).to_path_buf();
        let mut builder = WalkBuilder::new(&root);
        let (hidden, rules) = (self.hidden, self.ignore_rules);
        builder
            // Every filter `ignore` has is on unless it is turned off, and
            // one left on would leave files out without a word.
            .standard_filters(false)
            .parents(rules)
            .ignore(rules)
            .git_ignore(rules)
            .git_exclude(rules)
            .git_global(rules)
            // `ignore` has a filter for hidden names, and lets a line such
            // as `!.env` in an ignore file bring a hidden file back. Here
            // only `--hidden` does that.
            .filter_entry(move |entry| {
                hidden || entry.depth() == 0 || !is_hidden(entry.file_name())
            })
            .follow_links(false)
            .sort_by_file_name(Ord::cmp);
        builder.build().flat_map(move |entry| {
            let mut file = None;
            let mut said = Vec::new();
            match entry {
                Ok(entry) => {
                    // What is wrong with the ignore files of a folder comes
                    // with the folder, which is read all the same.
                    if let Some(err) = entry.error() {
                        say(err, None, &given, &mut said);
                    }
                    let is_file = entry.file_type().is_some_and(|kind| kind.is_file());
                    if is_file && self.wants(entry.file_name()) {
                        let path = entry.into_path();
                        let path = match path.strip_prefix(&root) {
                            Ok(below) if implied => below.to_path_buf(),
                            _ => path,
                        };
                        file = Some(Input::File { path, named: false });
                    }
                }
                Err(err) => say(&err, None, &given, &mut said),
            }
            file.into_iter().chain(said)
        })
    }

    /// Whether the globs let a file of this name, found under a folder, be
    /// searched: it matches one to include, if there is any, and none to
    /// exclude.
    fn wants(&self, name: &OsStr) -> bool {
        self.include.as_ref().map_or(true, |globs| globs.matches(name))
            && !self.exclude.as_ref().is_some_and(|globs| globs.matches(name))
    }
}

fn is_stdin(path: &Path) -> bool {
    path.as_os_str() == "-"
}

fn is_hidden(name: &OsStr) -> bool {
    name.as_encoded_bytes().starts_with(b".")
}

/// `folder` with the slashes it ends in cut down to one: `tree/` for
/// `tree//`, and `./` for `.///`. The files under it are named with what
/// is left, as in grep, which names `tree/a.txt` for `tree//`.
///
/// The rule is that of grep, and so are its two odd ends: `//` on its own
/// is left as it is, and `///` is `/`. Slashes anywhere else are left
/// alone.
fn with_one_slash_at_the_end(folder: &Path) -> &Path {
    let bytes = folder.as_os_str().as_encoded_bytes();
    let mut len = bytes.len();
    if len > 2 && bytes[len - 1] == b'/' {
        while len > 1 && bytes[len - 2] == b'/' {
            len -= 1;
        }
    }
    cut_to(folder, len)
}

/// The first `len` bytes of `path`, the last of which is a `/`.
#[cfg(unix)]
fn cut_to(path: &Path, len: usize) -> &Path {
    use std::os::unix::ffi::OsStrExt;

    Path::new(OsStr::from_bytes(&path.as_os_str().as_bytes()[..len]))
}

/// The first `len` bytes of `path`, the last of which is a `/`. Only text
/// can be cut here, so a path that is not valid UTF-8 is left as it is.
#[cfg(not(unix))]
fn cut_to(path: &Path, len: usize) -> &Path {
    path.to_str().map_or(path, |text| Path::new(&text[..len]))
}

/// Adds to `said` what there is to say of an error of the walk under
/// `root`: a failure for a folder that could not be read, and a warning for
/// a line of an ignore file that cannot be used. One error can hold
/// several, as it does for an ignore file with two such lines. `path` is the
/// one the errors around `err` gave for it, if any did.
///
/// `root` is the folder as it was given. An error about the folder itself
/// names it that way, also when the walk was handed it with fewer slashes
/// at its end: two paths are the same when their parts are.
fn say(err: &ignore::Error, path: Option<&Path>, root: &Path, said: &mut Vec<Input>) {
    use ignore::Error;

    let at = |path: Option<&Path>| path.filter(|&path| path != root).unwrap_or(root).to_path_buf();
    match err {
        Error::Partial(errs) => errs.iter().for_each(|err| say(err, path, root, said)),
        Error::WithPath { path, err } => say(err, Some(path), root, said),
        Error::WithDepth { err, .. } => say(err, path, root, said),
        Error::Io(error) => said.push(Input::Failed { path: at(path), error: os_error(error) }),
        // What is left is about a line of an ignore file, and says what is
        // wrong in its own words, as in `line 2: error parsing glob
        // '[z-a]': invalid range; 'z' > 'a'`. The rule on that line is not
        // gone by, and nothing is kept from being searched.
        err => said.push(Input::Warning { path: at(path), reason: err.to_string() }),
    }
}

/// The error of the operating system that `error` is or was made from, so
/// that the message for a folder is the operating system's. `ignore` hands
/// on what its walker says of a folder inside an `io::Error` of its own,
/// worded `IO error for operation on PATH: ...`.
fn os_error(error: &io::Error) -> io::Error {
    let mut source: Option<&(dyn std::error::Error + 'static)> = Some(error);
    while let Some(err) = source {
        let inner = err.downcast_ref::<io::Error>();
        if let Some(code) = inner.and_then(io::Error::raw_os_error) {
            return io::Error::from_raw_os_error(code);
        }
        // The error an `io::Error` was made from is not its `source()`.
        source = match inner.and_then(io::Error::get_ref) {
            Some(made_from) => Some(made_from),
            None => err.source(),
        };
    }
    io::Error::new(error.kind(), error.to_string())
}

/// Globs for the names of files. `ignore` has no matcher for bare globs, so
/// they are the globs of one file type, which it matches against the name of
/// a file and not its path.
struct Globs(Types);

impl Globs {
    /// The name the file type goes by inside `ignore`.
    const TYPE: &'static str = "glob";

    /// `None` when there are no globs. `flag` is what they were given to.
    fn new(flag: &'static str, globs: &[String]) -> Result<Option<Globs>, InvalidGlob> {
        if globs.is_empty() {
            return Ok(None);
        }
        let invalid = |glob: &str, reason: &str| InvalidGlob {
            flag,
            glob: glob.to_string(),
            reason: reason.to_string(),
        };
        let mut builder = TypesBuilder::new();
        for glob in globs {
            // `ignore` takes both, and neither can match the name of a file.
            // Left alone, a glob like `src/*.rs` would leave every file out
            // without a word.
            if glob.is_empty() {
                return Err(invalid(glob, "an empty glob matches no file name"));
            }
            if glob.contains('/') {
                let reason = "a glob is tried on the name of a file, which has no '/'";
                return Err(invalid(glob, reason));
            }
            builder
                .add(Self::TYPE, glob)
                .map_err(|err| invalid(glob, &err.to_string()))?;
        }
        builder.select(Self::TYPE);
        match builder.build() {
            Ok(types) => Ok(Some(Globs(types))),
            Err(ignore::Error::Glob { glob, err }) => {
                Err(invalid(glob.as_deref().unwrap_or_default(), &err))
            }
            Err(err) => Err(invalid("", &err.to_string())),
        }
    }

    fn matches(&self, name: &OsStr) -> bool {
        self.0.matched(Path::new(name), false).is_whitelist()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn globs(globs: &[&str]) -> Globs {
        let globs: Vec<String> = globs.iter().map(|glob| glob.to_string()).collect();
        Globs::new("--include", &globs).unwrap().unwrap()
    }

    fn invalid(flag: &'static str, glob: &str) -> InvalidGlob {
        Globs::new(flag, &[glob.to_string()]).err().unwrap()
    }

    fn walk(include: &[&str], exclude: &[&str]) -> Walk {
        let strings = |globs: &[&str]| globs.iter().map(|glob| glob.to_string()).collect();
        let options = Options {
            recursive: true,
            hidden: false,
            ignore_rules: false,
            include: strings(include),
            exclude: strings(exclude),
        };
        Walk::new(&options).unwrap()
    }

    /// What is said of an error of a walk under `tree`: whether it is a
    /// failure, the path, the message, and the code of the operating system.
    fn said(err: ignore::Error) -> Vec<(bool, String, String, Option<i32>)> {
        let mut said = Vec::new();
        say(&err, None, Path::new("tree"), &mut said);
        let told = |input| match input {
            Input::Failed { path, error } => {
                (true, path.to_str().unwrap().to_string(), error.to_string(), error.raw_os_error())
            }
            Input::Warning { path, reason } => {
                (false, path.to_str().unwrap().to_string(), reason, None)
            }
            _ => panic!("nothing to say"),
        };
        said.into_iter().map(told).collect()
    }

    fn with_path(path: &str, err: ignore::Error) -> ignore::Error {
        ignore::Error::WithPath { path: PathBuf::from(path), err: Box::new(err) }
    }

    fn bad_line(line: u64, glob: &str, reason: &str) -> ignore::Error {
        let err = ignore::Error::Glob { glob: Some(glob.to_string()), err: reason.to_string() };
        ignore::Error::WithLineNumber { line, err: Box::new(err) }
    }

    /// An error that was made from another, as the walker's is from the
    /// operating system's.
    #[derive(Debug)]
    struct MadeFrom(io::Error);

    impl std::fmt::Display for MadeFrom {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "IO error for operation on tree/locked: {}", self.0)
        }
    }

    impl std::error::Error for MadeFrom {
        fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
            Some(&self.0)
        }
    }

    #[test]
    fn folder_that_cannot_be_read_fails_with_the_error_of_the_operating_system() {
        let denied = || io::Error::from_raw_os_error(13);
        let plain = denied().to_string();
        let expected = [(true, "tree/locked".to_string(), plain.clone(), Some(13))];

        let err = with_path("tree/locked", ignore::Error::Io(denied()));
        assert_eq!(said(err), expected);

        // As `ignore` hands it on: inside an error of its own, with a depth.
        let wrapped = io::Error::new(io::ErrorKind::PermissionDenied, MadeFrom(denied()));
        assert_ne!(wrapped.to_string(), plain);
        let err = with_path("tree/locked", ignore::Error::Io(wrapped));
        let err = ignore::Error::WithDepth { depth: 1, err: Box::new(err) };
        assert_eq!(said(err), expected);
    }

    #[test]
    fn error_that_is_not_of_the_operating_system_fails_in_its_own_words() {
        let err = io::Error::new(io::ErrorKind::InvalidData, "stream did not contain valid UTF-8");
        let err = with_path("tree/.ignore", ignore::Error::Io(err));
        let expected = "stream did not contain valid UTF-8".to_string();
        assert_eq!(said(err), [(true, "tree/.ignore".to_string(), expected, None)]);
    }

    #[test]
    fn error_without_a_path_is_about_the_folder_that_is_walked() {
        let err = ignore::Error::Io(io::Error::from_raw_os_error(13));
        assert_eq!(said(err)[0].1, "tree");
    }

    #[test]
    fn error_about_the_folder_that_is_walked_names_it_as_it_was_given() {
        let denied = || ignore::Error::Io(io::Error::from_raw_os_error(13));
        let named = |root: &str, path: &str| {
            let mut said = Vec::new();
            say(&with_path(path, denied()), None, Path::new(root), &mut said);
            match said.pop() {
                Some(Input::Failed { path, .. }) => path.to_str().unwrap().to_string(),
                _ => panic!("no failure"),
            }
        };
        // The walk is handed `tree/` for `tree//`.
        assert_eq!(named("tree//", "tree/"), "tree//");
        assert_eq!(named("tree", "tree"), "tree");
        assert_eq!(named(".///", "./"), ".///");
        // What is under the folder is named as the walk names it.
        assert_eq!(named("tree//", "tree/locked"), "tree/locked");
        assert_eq!(named("tree//", "tree/tree"), "tree/tree");
    }

    #[test]
    fn slashes_in_a_row_at_the_end_of_a_folder_are_cut_down_to_one() {
        // (folder, what the walk is handed)
        let cases = [
            ("tree//", "tree/"),
            ("tree///", "tree/"),
            ("tree/sub////", "tree/sub/"),
            (".//", "./"),
            ("..//", "../"),
            ("/tmp//", "/tmp/"),
            ("a//", "a/"),
            // As in grep, `//` alone stays and `///` is the root.
            ("///", "/"),
            ("////", "/"),
            ("//", "//"),
            // Nothing to cut.
            ("tree", "tree"),
            ("tree/", "tree/"),
            (".", "."),
            ("./", "./"),
            ("/", "/"),
            ("", ""),
            // Slashes anywhere else are left alone.
            ("tree//sub", "tree//sub"),
            ("tree//sub//", "tree//sub/"),
            ("//tree", "//tree"),
            ("//tree//", "//tree/"),
            ("tree/.//", "tree/./"),
            ("café//", "café/"),
        ];
        for (folder, expected) in cases {
            let cut = with_one_slash_at_the_end(Path::new(folder));
            assert_eq!(cut.as_os_str(), expected, "{folder}");
        }
    }

    #[test]
    #[cfg(unix)]
    fn slashes_are_cut_at_the_end_of_a_folder_that_is_not_utf8() {
        use std::os::unix::ffi::OsStrExt;

        let folder = Path::new(OsStr::from_bytes(b"tr\xe9e///"));
        let cut = with_one_slash_at_the_end(folder);
        assert_eq!(cut.as_os_str().as_bytes(), b"tr\xe9e/");
    }

    #[test]
    fn each_line_of_an_ignore_file_that_cannot_be_used_is_a_warning_of_its_own() {
        let lines = vec![
            bad_line(2, "[z-a]", "invalid range; 'z' > 'a'"),
            bad_line(4, "a[", "unclosed class"),
        ];
        let err = with_path("tree/.gitignore", ignore::Error::Partial(lines));
        let other = with_path("tree/.ignore", bad_line(1, "[b-a]", "invalid range; 'b' > 'a'"));
        let said = said(ignore::Error::Partial(vec![err, other]));
        let expected = [
            ("tree/.gitignore", "line 2: error parsing glob '[z-a]': invalid range; 'z' > 'a'"),
            ("tree/.gitignore", "line 4: error parsing glob 'a[': unclosed class"),
            ("tree/.ignore", "line 1: error parsing glob '[b-a]': invalid range; 'b' > 'a'"),
        ];
        let expected =
            expected.map(|(path, reason)| (false, path.to_string(), reason.to_string(), None));
        assert_eq!(said, expected);
    }

    // A folder that cannot be read next to an ignore file with a line that
    // cannot be used: one is a failure and the other is not.
    #[test]
    fn failure_and_warning_in_one_error_are_told_apart() {
        let folder = with_path("tree/locked", ignore::Error::Io(io::Error::from_raw_os_error(13)));
        let line = with_path("tree/.ignore", bad_line(1, "a[", "unclosed class"));
        let said = said(ignore::Error::Partial(vec![line, folder]));
        let kinds: Vec<(bool, &str)> =
            said.iter().map(|(failure, path, ..)| (*failure, path.as_str())).collect();
        assert_eq!(kinds, [(false, "tree/.ignore"), (true, "tree/locked")]);
    }

    #[test]
    fn glob_is_tried_on_the_whole_name() {
        // (glob, name, whether it matches)
        let cases = [
            ("*.rs", "main.rs", true),
            ("*.rs", ".rs", true),
            ("*.rs", "main.rs.bak", false),
            ("*.rs", "main.rss", false),
            ("*.rs", "rs", false),
            ("main", "main", true),
            ("main", "main.rs", false),
            ("main", "domain", false),
            ("Cargo.lock", "Cargo.lock", true),
            ("Cargo.lock", "Cargo.locks", false),
            ("test_*", "test_walk.rs", true),
            ("test_*", "my_test_walk.rs", false),
            ("*test*", "my_test_walk.rs", true),
            ("*", "anything at all", true),
        ];
        for (glob, name, matches) in cases {
            assert_eq!(globs(&[glob]).matches(OsStr::new(name)), matches, "{glob} on {name}");
        }
    }

    #[test]
    fn glob_syntax() {
        // (glob, name, whether it matches)
        let cases = [
            // `?` is any one character of ASCII.
            ("a?.txt", "ab.txt", true),
            ("a?.txt", "a.txt", false),
            ("a?.txt", "abc.txt", false),
            // A class, a range, and a class turned round with `!` or `^`.
            ("[abc].txt", "b.txt", true),
            ("[abc].txt", "d.txt", false),
            ("[a-c][0-9]", "b7", true),
            ("[a-c][0-9]", "d7", false),
            ("[!a-c]x", "dx", true),
            ("[!a-c]x", "bx", false),
            ("[^a-c]x", "dx", true),
            ("[^a-c]x", "bx", false),
            // Braces hold alternatives.
            ("*.{rs,toml}", "main.rs", true),
            ("*.{rs,toml}", "Cargo.toml", true),
            ("*.{rs,toml}", "Cargo.lock", false),
            ("*.{rs,toml}", "a.{rs,toml}", false),
            // A backslash, or a class of one, makes a character stand for
            // itself.
            (r"\*.rs", "*.rs", true),
            (r"\*.rs", "main.rs", false),
            ("[*].rs", "*.rs", true),
            ("[*].rs", "main.rs", false),
            (r"a\?", "a?", true),
            (r"a\?", "ab", false),
            // What is special at the start of a line of `.gitignore` is not
            // special here.
            ("!*.rs", "!main.rs", true),
            ("!*.rs", "main.rs", false),
            ("#notes", "#notes", true),
            ("a ", "a ", true),
            ("a ", "a", false),
            // `**` is no more than `*` where there are no folders.
            ("a**z", "a to z", true),
        ];
        for (glob, name, matches) in cases {
            assert_eq!(globs(&[glob]).matches(OsStr::new(name)), matches, "{glob} on {name}");
        }
    }

    #[test]
    fn glob_goes_by_case_and_does_not_set_hidden_names_apart() {
        assert!(!globs(&["*.rs"]).matches(OsStr::new("MAIN.RS")));
        assert!(!globs(&["*.RS"]).matches(OsStr::new("main.rs")));
        assert!(globs(&["*.rs"]).matches(OsStr::new(".hidden.rs")));
        assert!(globs(&["*"]).matches(OsStr::new(".env")));
    }

    // `ignore` matches bytes. A character outside ASCII is two or more.
    #[test]
    fn question_mark_is_one_byte_and_not_one_character() {
        assert!(!globs(&["caf?.txt"]).matches(OsStr::new("café.txt")));
        assert!(globs(&["caf??.txt"]).matches(OsStr::new("café.txt")));
        assert!(globs(&["caf*.txt"]).matches(OsStr::new("café.txt")));
        assert!(globs(&["café.txt"]).matches(OsStr::new("café.txt")));
    }

    #[test]
    #[cfg(unix)]
    fn glob_is_tried_on_a_name_that_is_not_utf8() {
        use std::os::unix::ffi::OsStrExt;

        let name = OsStr::from_bytes(b"caf\xe9.txt");
        assert!(globs(&["*.txt"]).matches(name));
        assert!(globs(&["caf?.txt"]).matches(name));
        assert!(!globs(&["*.rs"]).matches(name));
    }

    #[test]
    fn any_one_of_several_globs_can_match() {
        let globs = globs(&["*.rs", "Cargo.*", "*.md"]);
        for name in ["main.rs", "Cargo.toml", "Cargo.lock", "README.md"] {
            assert!(globs.matches(OsStr::new(name)), "{name}");
        }
        for name in ["main.c", "cargo.toml", "md"] {
            assert!(!globs.matches(OsStr::new(name)), "{name}");
        }
    }

    #[test]
    fn no_globs_is_no_matcher() {
        assert!(Globs::new("--include", &[]).unwrap().is_none());
    }

    #[test]
    fn glob_that_cannot_be_used_is_named_with_its_flag_and_the_reason() {
        // (glob, reason)
        let cases = [
            ("[abc", "unclosed character class; missing ']'"),
            ("[z-a]", "invalid range; 'z' > 'a'"),
            (
                "*.{rs,toml",
                "unclosed alternate group; missing '}' (maybe escape '{' with '[{]'?)",
            ),
            (r"a\", r"dangling '\'"),
            ("", "an empty glob matches no file name"),
            ("src/*.rs", "a glob is tried on the name of a file, which has no '/'"),
            ("/main.rs", "a glob is tried on the name of a file, which has no '/'"),
            ("target/", "a glob is tried on the name of a file, which has no '/'"),
            ("**/*.rs", "a glob is tried on the name of a file, which has no '/'"),
        ];
        for flag in ["--include", "--exclude"] {
            for (glob, reason) in cases {
                let expected = InvalidGlob {
                    flag,
                    glob: glob.to_string(),
                    reason: reason.to_string(),
                };
                assert_eq!(invalid(flag, glob), expected);
            }
        }
    }

    #[test]
    fn first_glob_that_cannot_be_used_is_the_one_named() {
        let globs = ["*.rs", "[a", "[b"].map(String::from);
        assert_eq!(Globs::new("--exclude", &globs).err().unwrap().glob, "[a");

        let options = Options {
            recursive: false,
            hidden: false,
            ignore_rules: false,
            include: vec!["[a".to_string()],
            exclude: vec!["[b".to_string()],
        };
        let err = Walk::new(&options).err().unwrap();
        assert_eq!((err.flag, err.glob.as_str()), ("--include", "[a"));
    }

    #[test]
    fn file_is_wanted_when_it_is_included_and_not_excluded() {
        // (include, exclude, name, whether the file is searched)
        let cases: &[(&[&str], &[&str], &str, bool)] = &[
            (&[], &[], "Cargo.lock", true),
            (&["*.rs"], &[], "main.rs", true),
            (&["*.rs"], &[], "Cargo.lock", false),
            (&[], &["*.lock"], "main.rs", true),
            (&[], &["*.lock"], "Cargo.lock", false),
            (&["*.rs", "*.toml"], &[], "Cargo.toml", true),
            (&["*.rs", "*.toml"], &[], "Cargo.lock", false),
            (&[], &["*.lock", "*.md"], "README.md", false),
            (&[], &["*.lock", "*.md"], "main.rs", true),
            (&["*.rs"], &["test_*"], "main.rs", true),
            (&["*.rs"], &["test_*"], "test_main.rs", false),
            (&["*.rs"], &["test_*"], "test_data.txt", false),
            (&["*.rs"], &["test_*"], "notes.txt", false),
            // A file that both sides match is left out.
            (&["Cargo.lock"], &["*.lock"], "Cargo.lock", false),
            (&["*"], &["*"], "main.rs", false),
        ];
        for &(include, exclude, name, wanted) in cases {
            let walk = walk(include, exclude);
            assert_eq!(walk.wants(OsStr::new(name)), wanted, "{include:?} {exclude:?} {name}");
        }
    }
}
