//! Turns the paths on the command line into a sorted stream of files to search.

use std::ffi::OsStr;
use std::io;
use std::iter;
use std::path::{Path, PathBuf};

use ignore::types::{Types, TypesBuilder};
use walkdir::WalkDir;

pub struct Options {
    /// Search under a folder given as a path, and under the working directory
    /// when no path is given.
    pub recursive: bool,
    /// Search the hidden files and folders found under a folder too.
    pub hidden: bool,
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
}

/// What the paths on the command line stand for, and which of the files
/// under a folder are searched.
pub struct Walk {
    recursive: bool,
    hidden: bool,
    include: Option<Globs>,
    exclude: Option<Globs>,
}

impl Walk {
    /// Fails on the first glob that cannot be used, before anything is read.
    pub fn new(options: &Options) -> Result<Walk, InvalidGlob> {
        Ok(Walk {
            recursive: options.recursive,
            hidden: options.hidden,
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
    /// the working directory, searched because no path was given.
    ///
    /// A symlink is not followed and what it points at is not searched,
    /// unless it is `root` itself. Whatever else is not a regular file, such
    /// as a FIFO, is left out too: reading one could block for ever.
    ///
    /// Unless hidden files are asked for, a file or folder whose name starts
    /// with a dot is left out, and such a folder is not read. `root` is
    /// searched whatever its name is: it was asked for by name.
    ///
    /// The globs are tried on files only. A folder is gone into whatever its
    /// name is.
    fn files_under<'a>(&'a self, root: &Path, implied: bool) -> impl Iterator<Item = Input> + 'a {
        let root = root.to_path_buf();
        let walker = WalkDir::new(&root).follow_links(false).sort_by_file_name();
        let shown = move |entry: &walkdir::DirEntry| {
            self.hidden || entry.depth() == 0 || !is_hidden(entry.file_name())
        };
        walker.into_iter().filter_entry(shown).filter_map(move |entry| match entry {
            Ok(entry) if entry.file_type().is_file() && self.wants(entry.file_name()) => {
                let path = entry.into_path();
                let path = match path.strip_prefix(&root) {
                    Ok(below) if implied => below.to_path_buf(),
                    _ => path,
                };
                Some(Input::File { path, named: false })
            }
            Ok(_) => None,
            Err(err) => {
                let path = err.path().unwrap_or(&root).to_path_buf();
                // The one error of walkdir's that is not an I/O error is a
                // loop of symlinks, and it follows none.
                let error = err
                    .into_io_error()
                    .unwrap_or_else(|| io::Error::new(io::ErrorKind::Other, "cannot be walked"));
                Some(Input::Failed { path, error })
            }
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
            include: strings(include),
            exclude: strings(exclude),
        };
        Walk::new(&options).unwrap()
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
