use std::fs;
use std::path::Path;

use crate::util::{dir, minigrep};

/// Writes the files into `dir`, making the folders they are in. They are
/// written in the order given, which the tests keep different from the order
/// they are searched in.
fn write_tree(dir: &Path, files: &[(&str, &str)]) {
    for (path, content) in files {
        let path = dir.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
}

/// A file or folder with every permission taken away for as long as this
/// lives. They come back when it is dropped, also when the test fails: a
/// folder left locked could not be removed with the temp dir.
#[cfg(unix)]
struct Locked(std::path::PathBuf);

#[cfg(unix)]
impl Locked {
    fn new(path: std::path::PathBuf) -> Locked {
        use std::os::unix::fs::PermissionsExt;

        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        Locked(path)
    }

    /// False if it can be read all the same, as it can by root.
    fn keeps_readers_out(&self) -> bool {
        if self.0.is_dir() {
            fs::read_dir(&self.0).is_err()
        } else {
            fs::File::open(&self.0).is_err()
        }
    }
}

#[cfg(unix)]
impl Drop for Locked {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;

        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
    }
}

#[test]
fn r_searches_every_file_under_a_folder() {
    let dir = dir();
    write_tree(
        dir.path(),
        &[
            ("tree/sub/deep/c.txt", "blue fish\n"),
            ("tree/sub/b.txt", "two birds\nred fish\n"),
            ("tree/a.txt", "one fish\n"),
            ("elsewhere.txt", "no fish here\n"),
        ],
    );
    for flag in ["-r", "--recursive"] {
        minigrep(&dir)
            .args([flag, "fish", "tree"])
            .assert()
            .success()
            .stdout(
                "tree/a.txt:one fish\n\
                 tree/sub/b.txt:red fish\n\
                 tree/sub/deep/c.txt:blue fish\n",
            )
            .stderr("");
    }
}

#[test]
fn without_r_a_folder_is_reported_and_not_searched() {
    let dir = dir();
    write_tree(dir.path(), &[("tree/a.txt", "one fish\n")]);
    minigrep(&dir)
        .args(["fish", "tree"])
        .assert()
        .code(2)
        .stdout("")
        .stderr("minigrep: tree: Is a directory\n");
}

/// A tree with hidden files and folders in it, at the top and further down.
fn write_tree_with_hidden_parts(dir: &Path) {
    write_tree(
        dir,
        &[
            ("tree/a.txt", "plain fish\n"),
            ("tree/.hidden", "hidden fish\n"),
            ("tree/.git/config", "git fish\n"),
            ("tree/.git/objects/ab/cdef", "object fish\n"),
            ("tree/sub/.env", "env fish\n"),
            ("tree/sub/.cache/deep/data.txt", "cache fish\n"),
            ("tree/sub/b.txt", "sub fish\n"),
            ("tree/sub/not.hidden.txt", "dotted fish\n"),
        ],
    );
}

// A name that starts with a dot is hidden, and so is all that is under a
// hidden folder.
#[test]
fn r_leaves_out_hidden_files_and_folders() {
    let dir = dir();
    write_tree_with_hidden_parts(dir.path());
    let cases: [(&[&str], &str); 3] = [
        (
            &[],
            "tree/a.txt:plain fish\n\
             tree/sub/b.txt:sub fish\n\
             tree/sub/not.hidden.txt:dotted fish\n",
        ),
        (&["-c"], "tree/a.txt:1\ntree/sub/b.txt:1\ntree/sub/not.hidden.txt:1\n"),
        (&["-l"], "tree/a.txt\ntree/sub/b.txt\ntree/sub/not.hidden.txt\n"),
    ];
    for (flags, expected) in cases {
        minigrep(&dir)
            .args(flags)
            .args(["-r", "fish", "tree"])
            .assert()
            .success()
            .stdout(expected)
            .stderr("");
    }
    // Hidden files only: nothing is searched.
    minigrep(&dir)
        .args(["-r", "hidden|git|object|env|cache", "tree"])
        .assert()
        .code(1)
        .stdout("")
        .stderr("");
}

#[test]
fn r_with_no_path_leaves_out_hidden_files_and_folders() {
    let dir = dir();
    write_tree(
        dir.path(),
        &[
            (".git/config", "git fish\n"),
            (".hidden", "hidden fish\n"),
            ("a.txt", "plain fish\n"),
        ],
    );
    for folder in [&[][..], &["."]] {
        minigrep(&dir)
            .args(["-rl", "fish"])
            .args(folder)
            .assert()
            .success()
            .stdout(if folder.is_empty() { "a.txt\n" } else { "./a.txt\n" })
            .stderr("");
    }
}

#[test]
fn hidden_makes_r_search_hidden_files_and_folders_too() {
    let dir = dir();
    write_tree_with_hidden_parts(dir.path());
    minigrep(&dir)
        .args(["-r", "--hidden", "fish", "tree"])
        .assert()
        .success()
        .stdout(
            "tree/.git/config:git fish\n\
             tree/.git/objects/ab/cdef:object fish\n\
             tree/.hidden:hidden fish\n\
             tree/a.txt:plain fish\n\
             tree/sub/.cache/deep/data.txt:cache fish\n\
             tree/sub/.env:env fish\n\
             tree/sub/b.txt:sub fish\n\
             tree/sub/not.hidden.txt:dotted fish\n",
        )
        .stderr("");
    minigrep(&dir)
        .current_dir(dir.path().join("tree"))
        .args(["--hidden", "-rl", "git|hidden|env"])
        .assert()
        .success()
        .stdout(".git/config\n.hidden\nsub/.env\n")
        .stderr("");
}

// What is asked for by name is searched, whatever the name is. What is
// found under it goes by the rule again.
#[test]
fn r_searches_a_hidden_path_that_is_named_on_the_command_line() {
    let dir = dir();
    write_tree_with_hidden_parts(dir.path());
    write_tree(dir.path(), &[("tree/.git/.inner/x", "inner fish\n")]);
    let cases: [(&[&str], &str); 7] = [
        (&["tree/.hidden"], "hidden fish\n"),
        (
            &["tree/.git"],
            "tree/.git/config:git fish\ntree/.git/objects/ab/cdef:object fish\n",
        ),
        (
            &["tree/.git/"],
            "tree/.git/config:git fish\ntree/.git/objects/ab/cdef:object fish\n",
        ),
        (&["tree/.git/.inner"], "tree/.git/.inner/x:inner fish\n"),
        (&["tree/sub/.cache/deep"], "tree/sub/.cache/deep/data.txt:cache fish\n"),
        (
            &["tree/sub/.env", "tree/sub"],
            "tree/sub/.env:env fish\n\
             tree/sub/b.txt:sub fish\n\
             tree/sub/not.hidden.txt:dotted fish\n",
        ),
        (
            &["--hidden", "tree/.git"],
            "tree/.git/.inner/x:inner fish\n\
             tree/.git/config:git fish\n\
             tree/.git/objects/ab/cdef:object fish\n",
        ),
    ];
    for (paths, expected) in cases {
        minigrep(&dir)
            .args(["-r", "fish"])
            .args(paths)
            .assert()
            .success()
            .stdout(expected)
            .stderr("");
    }
    // From inside it, a hidden folder is the working directory like any other.
    minigrep(&dir)
        .current_dir(dir.path().join("tree/.git"))
        .args(["-r", "fish"])
        .assert()
        .success()
        .stdout("config:git fish\nobjects/ab/cdef:object fish\n")
        .stderr("");
}

#[test]
fn hidden_changes_nothing_without_r() {
    let dir = dir();
    write_tree_with_hidden_parts(dir.path());
    minigrep(&dir)
        .args(["--hidden", "fish", "tree/.hidden", "tree/a.txt"])
        .assert()
        .success()
        .stdout("tree/.hidden:hidden fish\ntree/a.txt:plain fish\n")
        .stderr("");
    minigrep(&dir)
        .args(["--hidden", "fish", "tree"])
        .assert()
        .code(2)
        .stdout("")
        .stderr("minigrep: tree: Is a directory\n");
}

// A hidden folder is not read at all, so it cannot fail to be read.
#[test]
#[cfg(unix)]
fn r_does_not_read_a_hidden_folder() {
    let dir = dir();
    write_tree(
        dir.path(),
        &[("tree/a.txt", "one fish\n"), ("tree/.locked/b.txt", "locked fish\n")],
    );
    let locked = Locked::new(dir.path().join("tree/.locked"));
    minigrep(&dir)
        .args(["-r", "fish", "tree"])
        .assert()
        .success()
        .stdout("tree/a.txt:one fish\n")
        .stderr("");
    if locked.keeps_readers_out() {
        minigrep(&dir)
            .args(["-r", "--hidden", "fish", "tree"])
            .assert()
            .code(2)
            .stdout("tree/a.txt:one fish\n")
            .stderr("minigrep: tree/.locked: Permission denied\n");
    }
}

/// A source tree in small. Every file has one line with `fish` in it.
fn write_source_tree(dir: &Path) {
    write_tree(
        dir,
        &[
            ("tree/Cargo.lock", "lock fish\n"),
            ("tree/Cargo.toml", "toml fish\n"),
            ("tree/README.md", "readme fish\n"),
            ("tree/src/main.rs", "main fish\n"),
            ("tree/src/test_main.rs", "test fish\n"),
            ("tree/src/deep/walk.rs", "walk fish\n"),
            ("tree/src/deep/notes.txt", "notes fish\n"),
            ("tree/vendor/dep.lock", "dep fish\n"),
        ],
    );
}

#[test]
fn include_makes_r_search_only_the_files_whose_name_matches() {
    let dir = dir();
    write_source_tree(dir.path());
    for flags in [&["--include", "*.rs"][..], &["--include=*.rs"]] {
        minigrep(&dir)
            .args(flags)
            .args(["-r", "fish", "tree"])
            .assert()
            .success()
            .stdout(
                "tree/src/deep/walk.rs:walk fish\n\
                 tree/src/main.rs:main fish\n\
                 tree/src/test_main.rs:test fish\n",
            )
            .stderr("");
    }
}

#[test]
fn exclude_makes_r_leave_out_the_files_whose_name_matches() {
    let dir = dir();
    write_source_tree(dir.path());
    for flags in [&["--exclude", "*.lock"][..], &["--exclude=*.lock"]] {
        minigrep(&dir)
            .args(flags)
            .args(["-rl", "fish", "tree"])
            .assert()
            .success()
            .stdout(
                "tree/Cargo.toml\n\
                 tree/README.md\n\
                 tree/src/deep/notes.txt\n\
                 tree/src/deep/walk.rs\n\
                 tree/src/main.rs\n\
                 tree/src/test_main.rs\n",
            )
            .stderr("");
    }
}

#[test]
fn include_and_exclude_can_be_given_several_times() {
    let dir = dir();
    write_source_tree(dir.path());
    minigrep(&dir)
        .args(["-rl", "fish", "tree"])
        .args(["--include", "*.rs", "--include", "Cargo.*", "--include=*.md"])
        .assert()
        .success()
        .stdout(
            "tree/Cargo.lock\n\
             tree/Cargo.toml\n\
             tree/README.md\n\
             tree/src/deep/walk.rs\n\
             tree/src/main.rs\n\
             tree/src/test_main.rs\n",
        )
        .stderr("");
    minigrep(&dir)
        .args(["-rl", "fish", "tree"])
        .args(["--exclude", "*.rs", "--exclude", "Cargo.*", "--exclude=*.md"])
        .assert()
        .success()
        .stdout("tree/src/deep/notes.txt\ntree/vendor/dep.lock\n")
        .stderr("");
}

// A file is searched when a glob to include matches its name and no glob to
// exclude does, in whatever order they are given.
#[test]
fn include_and_exclude_work_together_and_exclude_wins() {
    let dir = dir();
    write_source_tree(dir.path());
    let orders: [&[&str]; 3] = [
        &["--include=*.rs", "--include=*.lock", "--exclude=test_*", "--exclude=Cargo.*"],
        &["--exclude=Cargo.*", "--exclude=test_*", "--include=*.lock", "--include=*.rs"],
        &["--exclude=test_*", "--include=*.rs", "--exclude=Cargo.*", "--include=*.lock"],
    ];
    for flags in orders {
        minigrep(&dir)
            .args(["-rl", "fish", "tree"])
            .args(flags)
            .assert()
            .success()
            .stdout("tree/src/deep/walk.rs\ntree/src/main.rs\ntree/vendor/dep.lock\n")
            .stderr("");
    }
}

// The globs only pick among what is found under a folder.
#[test]
fn file_named_on_the_command_line_is_searched_whatever_the_globs_say() {
    let dir = dir();
    write_source_tree(dir.path());
    minigrep(&dir)
        .args(["-r", "fish", "--include=*.rs", "--exclude=*.lock"])
        .args(["tree/Cargo.lock", "tree/src/deep", "tree/README.md"])
        .assert()
        .success()
        .stdout(
            "tree/Cargo.lock:lock fish\n\
             tree/src/deep/walk.rs:walk fish\n\
             tree/README.md:readme fish\n",
        )
        .stderr("");
    minigrep(&dir)
        .args(["-r", "fish", "--exclude=*", "tree/Cargo.lock"])
        .assert()
        .success()
        .stdout("lock fish\n")
        .stderr("");
    minigrep(&dir)
        .args(["-r", "fish", "--include=*.rs", "-"])
        .write_stdin("piped fish\n")
        .assert()
        .success()
        .stdout("piped fish\n")
        .stderr("");
}

// A glob is tried on the names of files only. A folder is gone into whatever
// its name is, and is not left out by a glob that matches it.
#[test]
fn include_and_exclude_do_not_go_by_the_names_of_folders() {
    let dir = dir();
    write_source_tree(dir.path());
    write_tree(dir.path(), &[("tree/src/deep.rs/inner.txt", "inner fish\n")]);
    minigrep(&dir)
        .args(["-rl", "fish", "--include=*.txt", "tree"])
        .assert()
        .success()
        .stdout("tree/src/deep/notes.txt\ntree/src/deep.rs/inner.txt\n")
        .stderr("");
    minigrep(&dir)
        .args(["-rl", "fish", "--exclude=src", "--exclude=deep*", "--include=*.rs", "tree"])
        .assert()
        .success()
        .stdout("tree/src/deep/walk.rs\ntree/src/main.rs\ntree/src/test_main.rs\n")
        .stderr("");
}

#[test]
fn files_left_out_by_a_glob_are_no_match_and_get_no_count() {
    let dir = dir();
    write_source_tree(dir.path());
    minigrep(&dir)
        .args(["-rc", "walk|notes", "--include=*.rs", "tree"])
        .assert()
        .success()
        .stdout(
            "tree/src/deep/walk.rs:1\n\
             tree/src/main.rs:0\n\
             tree/src/test_main.rs:0\n",
        )
        .stderr("");
    // `readme fish` is in `README.md` only.
    for flags in [&["--include=*.rs"][..], &["--exclude=*.md"], &["--include=*.py"]] {
        minigrep(&dir)
            .args(["-r", "readme", "tree"])
            .args(flags)
            .assert()
            .code(1)
            .stdout("")
            .stderr("");
    }
}

#[test]
fn include_and_exclude_work_with_no_path() {
    let dir = dir();
    write_source_tree(dir.path());
    minigrep(&dir)
        .current_dir(dir.path().join("tree"))
        .args(["-rl", "fish", "--include=*.{toml,lock}", "--exclude=dep*"])
        .assert()
        .success()
        .stdout("Cargo.lock\nCargo.toml\n")
        .stderr("");
}

// Each filter leaves out on its own account: a glob cannot bring back a
// hidden file or a binary one.
#[test]
fn include_does_not_bring_back_hidden_or_binary_files() {
    let dir = dir();
    write_tree(
        dir.path(),
        &[
            ("tree/a.cfg", "plain fish\n"),
            ("tree/.hidden.cfg", "hidden fish\n"),
            ("tree/.git/x.cfg", "git fish\n"),
            ("tree/b.cfg", "binary\0 fish\n"),
        ],
    );
    minigrep(&dir)
        .args(["-r", "fish", "--include=*.cfg", "tree"])
        .assert()
        .success()
        .stdout("tree/a.cfg:plain fish\n")
        .stderr("");
    minigrep(&dir)
        .args(["-r", "fish", "--include=*.cfg", "--hidden", "--binary", "tree"])
        .assert()
        .success()
        .stdout(
            "tree/.git/x.cfg:git fish\n\
             tree/.hidden.cfg:hidden fish\n\
             tree/a.cfg:plain fish\n",
        )
        .stderr("minigrep: tree/b.cfg: binary file matches\n");
    minigrep(&dir)
        .args(["-rl", "fish", "--exclude=.*", "--hidden", "tree"])
        .assert()
        .success()
        .stdout("tree/.git/x.cfg\ntree/a.cfg\n")
        .stderr("");
}

#[test]
fn include_and_exclude_change_nothing_without_r() {
    let dir = dir();
    write_source_tree(dir.path());
    minigrep(&dir)
        .args(["fish", "--include=*.rs", "--exclude=*.lock"])
        .args(["tree/Cargo.lock", "tree/README.md"])
        .assert()
        .success()
        .stdout("tree/Cargo.lock:lock fish\ntree/README.md:readme fish\n")
        .stderr("");
}

// The names are compared as they are, capitals and all, also with `-i`.
#[test]
fn include_and_exclude_go_by_case() {
    let dir = dir();
    write_tree(dir.path(), &[("tree/a.RS", "big fish\n"), ("tree/b.rs", "small fish\n")]);
    minigrep(&dir)
        .args(["-ri", "FISH", "--include=*.rs", "tree"])
        .assert()
        .success()
        .stdout("tree/b.rs:small fish\n")
        .stderr("");
}

// Every place the rules are read in, and none of them counts.
#[test]
fn no_ignore_makes_r_search_what_the_rules_leave_out() {
    let dir = dir();
    write_tree(
        dir.path(),
        &[
            ("tree/.gitignore", "ignored.txt\nbuild/\n"),
            ("tree/.ignore", "unwanted.txt\n"),
            ("tree/.git/info/exclude", "excluded.txt\n"),
            ("home/.config/git/ignore", "*.swp\n"),
            ("tree/a.txt", "plain fish\n"),
            ("tree/a.swp", "swap fish\n"),
            ("tree/build/out.txt", "built fish\n"),
            ("tree/excluded.txt", "excluded fish\n"),
            ("tree/ignored.txt", "ignored fish\n"),
            ("tree/unwanted.txt", "unwanted fish\n"),
        ],
    );
    minigrep(&dir)
        .args(["-r", "fish", "tree"])
        .assert()
        .success()
        .stdout("tree/a.txt:plain fish\n")
        .stderr("");
    let all = "tree/a.swp:swap fish\n\
               tree/a.txt:plain fish\n\
               tree/build/out.txt:built fish\n\
               tree/excluded.txt:excluded fish\n\
               tree/ignored.txt:ignored fish\n\
               tree/unwanted.txt:unwanted fish\n";
    minigrep(&dir)
        .args(["-r", "--no-ignore", "fish", "tree"])
        .assert()
        .success()
        .stdout(all)
        .stderr("");
    // Hidden files are another matter: the ignore files themselves, and
    // what is in `.git`, are still left out.
    minigrep(&dir)
        .args(["-r", "--no-ignore", "txt", "tree"])
        .assert()
        .code(1)
        .stdout("")
        .stderr("");
    minigrep(&dir)
        .args(["-r", "--no-ignore", "--hidden", "-l", "txt", "tree"])
        .assert()
        .success()
        .stdout("tree/.git/info/exclude\ntree/.gitignore\ntree/.ignore\n")
        .stderr("");
}

// Each kind of line a `.gitignore` can have: a name, which counts at every
// depth, a folder, a path from the folder the file is in, a glob, and a `!`
// that takes a file back in. A `.gitignore` further down adds to the rules
// and has the last word under its folder.
#[test]
fn r_leaves_out_what_gitignore_files_say_to_leave_out() {
    let dir = dir();
    write_tree(
        dir.path(),
        &[
            (
                "tree/.gitignore",
                "# build output\nignored.txt\nbuild/\n/top.txt\n*.log\n!keep.log\n",
            ),
            ("tree/a.txt", "plain fish\n"),
            ("tree/ignored.txt", "ignored fish\n"),
            ("tree/build/out.txt", "built fish\n"),
            ("tree/build/deep/more.txt", "deep built fish\n"),
            ("tree/top.txt", "top fish\n"),
            ("tree/debug.log", "log fish\n"),
            ("tree/keep.log", "kept fish\n"),
            ("tree/sub/.gitignore", "local.txt\n!ignored.txt\n"),
            ("tree/sub/b.txt", "sub fish\n"),
            ("tree/sub/build/out.txt", "sub built fish\n"),
            ("tree/sub/debug.log", "sub log fish\n"),
            ("tree/sub/ignored.txt", "taken back fish\n"),
            ("tree/sub/local.txt", "local fish\n"),
            ("tree/sub/top.txt", "sub top fish\n"),
            ("tree/z/local.txt", "other local fish\n"),
        ],
    );
    let cases: [(&[&str], &str); 3] = [
        (
            &[],
            "tree/a.txt:plain fish\n\
             tree/keep.log:kept fish\n\
             tree/sub/b.txt:sub fish\n\
             tree/sub/ignored.txt:taken back fish\n\
             tree/sub/top.txt:sub top fish\n\
             tree/z/local.txt:other local fish\n",
        ),
        (
            &["-c"],
            "tree/a.txt:1\ntree/keep.log:1\ntree/sub/b.txt:1\ntree/sub/ignored.txt:1\n\
             tree/sub/top.txt:1\ntree/z/local.txt:1\n",
        ),
        (
            &["-l"],
            "tree/a.txt\ntree/keep.log\ntree/sub/b.txt\ntree/sub/ignored.txt\n\
             tree/sub/top.txt\ntree/z/local.txt\n",
        ),
    ];
    for (flags, expected) in cases {
        minigrep(&dir)
            .args(flags)
            .args(["-r", "fish", "tree"])
            .assert()
            .success()
            .stdout(expected)
            .stderr("");
    }
    // Ignored files only: nothing is searched.
    minigrep(&dir)
        .args(["-r", "ignored fish|built|log", "tree"])
        .assert()
        .code(1)
        .stdout("")
        .stderr("");
}

// The other places git has rules in: `info/exclude` in the `.git` folder of
// the repository, and one file for all the repositories of a user. That is
// `~/.config/git/ignore`, or the file `core.excludesFile` names in
// `~/.gitconfig`.
#[test]
fn r_goes_by_the_exclude_files_of_git() {
    let dir = dir();
    write_tree(
        dir.path(),
        &[
            ("tree/.git/info/exclude", "excluded.txt\n"),
            ("home/.config/git/ignore", "*.swp\n"),
            ("tree/a.txt", "plain fish\n"),
            ("tree/excluded.txt", "excluded fish\n"),
            ("tree/sub/a.swp", "swap fish\n"),
            ("tree/sub/excluded.txt", "sub excluded fish\n"),
            ("tree/sub/mine.txt", "my fish\n"),
        ],
    );
    minigrep(&dir)
        .args(["-r", "fish", "tree"])
        .assert()
        .success()
        .stdout("tree/a.txt:plain fish\ntree/sub/mine.txt:my fish\n")
        .stderr("");

    write_tree(
        dir.path(),
        &[
            ("home/.gitconfig", "[core]\n\texcludesFile = ~/mine\n"),
            ("home/mine", "mine.txt\n"),
        ],
    );
    minigrep(&dir)
        .args(["-r", "fish", "tree"])
        .assert()
        .success()
        .stdout("tree/a.txt:plain fish\ntree/sub/a.swp:swap fish\n")
        .stderr("");
}

// A `.ignore` file is written like a `.gitignore` and counts for more: its
// `!` takes back in what a `.gitignore` leaves out.
#[test]
fn r_goes_by_ignore_files_too() {
    let dir = dir();
    write_tree(
        dir.path(),
        &[
            ("tree/.gitignore", "*.log\n"),
            ("tree/.ignore", "notes.txt\n!wanted.log\n"),
            ("tree/a.txt", "plain fish\n"),
            ("tree/debug.log", "log fish\n"),
            ("tree/notes.txt", "noted fish\n"),
            ("tree/sub/notes.txt", "sub noted fish\n"),
            ("tree/sub/wanted.log", "wanted fish\n"),
        ],
    );
    minigrep(&dir)
        .args(["-r", "fish", "tree"])
        .assert()
        .success()
        .stdout("tree/a.txt:plain fish\ntree/sub/wanted.log:wanted fish\n")
        .stderr("");
}

// What is asked for by name is searched, whatever the rules say of it. What
// is found under it goes by the rules again.
#[test]
fn r_searches_an_ignored_path_that_is_named_on_the_command_line() {
    let dir = dir();
    write_tree(
        dir.path(),
        &[
            ("tree/.gitignore", "build/\n*.log\n"),
            ("tree/a.txt", "plain fish\n"),
            ("tree/debug.log", "log fish\n"),
            ("tree/build/out.txt", "built fish\n"),
            ("tree/build/out.log", "built log fish\n"),
        ],
    );
    minigrep(&dir)
        .args(["-r", "fish", "tree/build", "tree/debug.log"])
        .assert()
        .success()
        .stdout("tree/build/out.txt:built fish\ntree/debug.log:log fish\n")
        .stderr("");
    // The working directory, when no path is given, is asked for too.
    minigrep(&dir)
        .current_dir(dir.path().join("tree/build"))
        .args(["-r", "fish"])
        .assert()
        .success()
        .stdout("out.txt:built fish\n")
        .stderr("");
    minigrep(&dir)
        .current_dir(dir.path().join("tree"))
        .args(["-r", "fish"])
        .assert()
        .success()
        .stdout("a.txt:plain fish\n")
        .stderr("");
}

// The rules of a repository stop at its top: a `.gitignore` in a folder
// above it says nothing of the files in it, as in git. A `.ignore` knows of
// no repository and counts for all that is below it.
#[test]
fn r_keeps_the_rules_of_a_repository_inside_it() {
    let dir = dir();
    write_tree(
        dir.path(),
        &[
            ("tree/.git/HEAD", "ref: refs/heads/main\n"),
            ("tree/.gitignore", "*.txt\n"),
            ("tree/.ignore", "*.md\n"),
            ("tree/a.txt", "outer fish\n"),
            ("tree/plain/b.txt", "plain fish\n"),
            ("tree/plain/c.rs", "rusty fish\n"),
            ("tree/inner/.git/HEAD", "ref: refs/heads/main\n"),
            ("tree/inner/d.txt", "inner fish\n"),
            ("tree/inner/e.md", "marked fish\n"),
            ("tree/inner/sub/f.txt", "deep inner fish\n"),
        ],
    );
    let inner = "tree/inner/d.txt:inner fish\ntree/inner/sub/f.txt:deep inner fish\n";
    minigrep(&dir)
        .args(["-r", "fish", "tree"])
        .assert()
        .success()
        .stdout(format!("{inner}tree/plain/c.rs:rusty fish\n"))
        .stderr("");
    minigrep(&dir)
        .args(["-r", "fish", "tree/inner"])
        .assert()
        .success()
        .stdout(inner)
        .stderr("");
    // Inside the repository, the rules of the folders above the one that is
    // searched count.
    minigrep(&dir)
        .args(["-r", "fish", "tree/plain"])
        .assert()
        .success()
        .stdout("tree/plain/c.rs:rusty fish\n")
        .stderr("");
}

// Each filter leaves out on its own account. A `!` in an ignore file takes
// back what an ignore file left out, and not what is hidden.
#[test]
fn ignore_files_do_not_bring_back_hidden_files() {
    let dir = dir();
    write_tree(
        dir.path(),
        &[
            ("tree/.gitignore", "*.txt\n!.env\n!.config/\n!shown.txt\n"),
            ("tree/.env", "env fish\n"),
            ("tree/.config/settings", "settings fish\n"),
            ("tree/.config/b.txt", "hidden ignored fish\n"),
            ("tree/a.txt", "ignored fish\n"),
            ("tree/shown.txt", "shown fish\n"),
        ],
    );
    minigrep(&dir)
        .args(["-r", "fish", "tree"])
        .assert()
        .success()
        .stdout("tree/shown.txt:shown fish\n")
        .stderr("");
    // With `--hidden` the rules are still gone by, in a hidden folder too.
    minigrep(&dir)
        .args(["-r", "--hidden", "fish", "tree"])
        .assert()
        .success()
        .stdout(
            "tree/.config/settings:settings fish\n\
             tree/.env:env fish\n\
             tree/shown.txt:shown fish\n",
        )
        .stderr("");
}

// The globs pick among the files the rules have left.
#[test]
fn include_and_exclude_pick_among_the_files_the_rules_have_left() {
    let dir = dir();
    write_tree(
        dir.path(),
        &[
            ("tree/.gitignore", "build/\n"),
            ("tree/a.rs", "rusty fish\n"),
            ("tree/b.txt", "plain fish\n"),
            ("tree/build/c.rs", "built fish\n"),
        ],
    );
    minigrep(&dir)
        .args(["-r", "fish", "--include=*.rs", "tree"])
        .assert()
        .success()
        .stdout("tree/a.rs:rusty fish\n")
        .stderr("");
    minigrep(&dir)
        .args(["-r", "fish", "--exclude=*.rs", "tree"])
        .assert()
        .success()
        .stdout("tree/b.txt:plain fish\n")
        .stderr("");
}

#[test]
fn ignore_rules_and_no_ignore_change_nothing_without_r() {
    let dir = dir();
    write_tree(
        dir.path(),
        &[
            ("tree/.gitignore", "*.txt\n"),
            ("tree/a.txt", "ignored fish\n"),
        ],
    );
    for flags in [&[][..], &["--no-ignore"]] {
        minigrep(&dir)
            .args(flags)
            .args(["fish", "tree/a.txt"])
            .assert()
            .success()
            .stdout("ignored fish\n")
            .stderr("");
        minigrep(&dir)
            .args(flags)
            .args(["fish", "tree"])
            .assert()
            .code(2)
            .stdout("")
            .stderr("minigrep: tree: Is a directory\n");
    }
}

// An ignored folder is not read at all, so it cannot fail to be read.
#[test]
#[cfg(unix)]
fn r_does_not_read_an_ignored_folder() {
    let dir = dir();
    write_tree(
        dir.path(),
        &[
            ("tree/.gitignore", "locked/\n"),
            ("tree/a.txt", "one fish\n"),
            ("tree/locked/b.txt", "locked fish\n"),
        ],
    );
    let locked = Locked::new(dir.path().join("tree/locked"));
    if locked.keeps_readers_out() {
        minigrep(&dir)
            .args(["-r", "fish", "tree"])
            .assert()
            .success()
            .stdout("tree/a.txt:one fish\n")
            .stderr("");
    }
}

// The line is named, with the reason in the words of the `ignore` crate. It
// is a warning: the rule on that line is not gone by, the other lines of the
// file count, and the exit code is what it would be without the message.
#[test]
fn r_warns_of_a_line_of_an_ignore_file_that_cannot_be_used() {
    let dir = dir();
    write_tree(
        dir.path(),
        &[
            ("tree/.gitignore", "a.txt\n[z-a].txt\nb.txt\n\tc[\n"),
            ("tree/a.txt", "a fish\n"),
            ("tree/b.txt", "b fish\n"),
            ("tree/sub/.ignore", "[9-0]\n"),
            ("tree/sub/c.txt", "c fish\n"),
            ("tree/z.txt", "z fish\n"),
        ],
    );
    let in_gitignore = "minigrep: tree/.gitignore: line 2: error parsing glob '[z-a].txt': \
                        invalid range; 'z' > 'a'\n\
                        minigrep: tree/.gitignore: line 4: error parsing glob '\\tc[': \
                        unclosed character class; missing ']'\n";
    let in_ignore = "minigrep: tree/sub/.ignore: line 1: error parsing glob '[9-0]': \
                     invalid range; '9' > '0'\n";
    minigrep(&dir)
        .args(["-r", "fish", "tree"])
        .assert()
        .success()
        .stdout("tree/sub/c.txt:c fish\ntree/z.txt:z fish\n")
        .stderr(format!("{in_gitignore}{in_ignore}"));
    minigrep(&dir)
        .args(["-r", "whale", "tree"])
        .assert()
        .code(1)
        .stdout("")
        .stderr(format!("{in_gitignore}{in_ignore}"));
    // A file that cannot be read still makes the exit code 2.
    minigrep(&dir)
        .args(["-r", "fish", "tree", "missing"])
        .assert()
        .code(2)
        .stdout("tree/sub/c.txt:c fish\ntree/z.txt:z fish\n")
        .stderr(format!(
            "{in_gitignore}{in_ignore}minigrep: missing: No such file or directory\n"
        ));
    // With `--no-ignore` the files are not read.
    minigrep(&dir)
        .args(["-r", "--no-ignore", "whale", "tree"])
        .assert()
        .code(1)
        .stdout("")
        .stderr("");
}

// The order is that of the names as bytes, one folder at a time: a dot comes
// before a digit, capitals before small letters, `10` before `9`, and the
// files in the folder `b` come where `b` does, before `b.txt`.
#[test]
fn r_visits_files_in_file_name_order_within_each_folder() {
    let dir = dir();
    write_tree(
        dir.path(),
        &[
            ("tree/zebra.txt", "fish\n"),
            ("tree/b.txt", "fish\n"),
            ("tree/b/z.txt", "fish\n"),
            ("tree/9.txt", "fish\n"),
            ("tree/a.txt", "fish\n"),
            ("tree/b/a/y.txt", "fish\n"),
            ("tree/Beta.txt", "fish\n"),
            ("tree/10.txt", "fish\n"),
            ("tree/b/Y.txt", "fish\n"),
            ("tree/.first", "fish\n"),
            ("tree/b-side.txt", "fish\n"),
        ],
    );
    let expected = "tree/.first\n\
                    tree/10.txt\n\
                    tree/9.txt\n\
                    tree/Beta.txt\n\
                    tree/a.txt\n\
                    tree/b/Y.txt\n\
                    tree/b/a/y.txt\n\
                    tree/b/z.txt\n\
                    tree/b-side.txt\n\
                    tree/b.txt\n\
                    tree/zebra.txt\n";
    for _ in 0..3 {
        minigrep(&dir)
            .args(["-rl", "--hidden", "fish", "tree"])
            .assert()
            .success()
            .stdout(expected)
            .stderr("");
    }
}

/// Writes a tree of 400 files into `dir`: `tree/NN/MM.txt`, twenty to a
/// folder. Each holds its own number on a line of fish between two lines of
/// birds. That is many times what goes to one thread at a time.
fn write_large_tree(dir: &Path) {
    for number in (0..400).rev() {
        let folder = dir.join(format!("tree/{:02}", number / 20));
        fs::create_dir_all(&folder).unwrap();
        let content = format!("a bird\nfish {number}\na bird\n");
        fs::write(folder.join(format!("{:02}.txt", number % 20)), content).unwrap();
    }
}

/// The path of a file of that tree.
fn in_large_tree(number: usize) -> String {
    format!("tree/{:02}/{:02}.txt", number / 20, number % 20)
}

// The files are searched on several threads, and the output is as if they
// had been searched one after another.
#[test]
fn r_prints_the_files_of_a_large_tree_in_file_name_order() {
    let dir = dir();
    write_large_tree(dir.path());
    let lines = |line: &dyn Fn(usize) -> String| (0..400).map(line).collect::<String>();
    let cases: [(&[&str], String); 5] = [
        (&[], lines(&|n| format!("{}:fish {n}\n", in_large_tree(n)))),
        (&["-n"], lines(&|n| format!("{}:2:fish {n}\n", in_large_tree(n)))),
        (&["-c"], lines(&|n| format!("{}:1\n", in_large_tree(n)))),
        (&["-l"], lines(&|n| format!("{}\n", in_large_tree(n)))),
        (&["-o"], lines(&|n| format!("{}:fish\n", in_large_tree(n)))),
    ];
    for (flags, expected) in cases {
        minigrep(&dir)
            .args(flags)
            .args(["-r", "fish", "tree"])
            .assert()
            .code(0)
            .stdout(expected)
            .stderr("");
    }
    minigrep(&dir).args(["-r", "cats", "tree"]).assert().code(1).stdout("");
    minigrep(&dir).args(["-rq", "fish 399", "tree"]).assert().code(0).stdout("");
    // One line from the end of the tree and one from the start.
    minigrep(&dir)
        .args(["-r", "-e", "fish 399", "-e", "fish 0", "tree"])
        .assert()
        .code(0)
        .stdout("tree/00/00.txt:fish 0\ntree/19/19.txt:fish 399\n");
}

// The `--` between groups goes between the lines of two files, whichever
// thread searched them.
#[test]
fn r_separates_the_groups_of_a_large_tree() {
    let dir = dir();
    write_large_tree(dir.path());
    let group = |n: usize| {
        let path = in_large_tree(n);
        format!("{path}-1-a bird\n{path}:2:fish {n}\n{path}-3-a bird\n")
    };
    let groups: Vec<String> = (0..400).filter(|n| n % 10 == 7).map(group).collect();
    minigrep(&dir)
        .args(["-rn", "-C", "1", "fish [0-9]*7$", "tree"])
        .assert()
        .code(0)
        .stdout(groups.join("--\n"));
}

// A file among them that prints more than is held in memory for a file
// while it waits for its turn, which is 1 MiB.
#[test]
fn r_prints_a_file_with_a_great_deal_of_output_in_its_place() {
    let dir = dir();
    write_large_tree(dir.path());
    let deal: String = (0..150_000).map(|n| format!("a great deal of fish {n}\n")).collect();
    assert!(deal.len() > 3 << 20);
    fs::write(dir.path().join(in_large_tree(207)), &deal).unwrap();
    let mut expected = String::new();
    for number in 0..400 {
        let path = in_large_tree(number);
        match number {
            207 => deal.lines().for_each(|line| expected += &format!("{path}:{line}\n")),
            _ => expected += &format!("{path}:fish {number}\n"),
        }
    }
    let output = minigrep(&dir).args(["-r", "fish", "tree"]).output().unwrap();
    assert!(output.status.success());
    // Compared by hand: a failure would print both, megabytes of them.
    assert!(output.stdout == expected.as_bytes());
    assert!(output.stderr.is_empty());
}

// What is said about a file on stderr comes where the file has its place,
// after the lines of the files before it.
#[test]
#[cfg(unix)]
fn r_reports_each_file_of_a_large_tree_in_its_place() {
    use crate::util::minigrep_std;

    let dir = dir();
    write_large_tree(dir.path());
    fs::write(dir.path().join(in_large_tree(150)), b"fish \0\n").unwrap();
    let file = Locked::new(dir.path().join(in_large_tree(250)));
    // The folder of the files 360 to 379.
    let folder = Locked::new(dir.path().join("tree/18"));
    if !file.keeps_readers_out() || !folder.keeps_readers_out() {
        return;
    }
    let mut expected = String::new();
    for number in (0..400).filter(|number| number / 20 != 18) {
        let path = in_large_tree(number);
        expected += &match number {
            150 => format!("minigrep: {path}: binary file matches\n"),
            250 => format!("minigrep: {path}: Permission denied\n"),
            _ => format!("{path}:fish {number}\n"),
        };
        if number == 359 {
            expected += "minigrep: tree/18: Permission denied\n";
        }
    }
    let log = dir.path().join("log");
    let both = fs::File::create(&log).unwrap();
    let status = minigrep_std(&dir)
        .args(["-r", "--binary", "fish", "tree"])
        .stdout(both.try_clone().unwrap())
        .stderr(both)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(2));
    assert_eq!(fs::read_to_string(&log).unwrap(), expected);
}

// Files and standard input that are named are searched where they are
// named, between the files of the folders around them.
#[test]
fn r_searches_what_is_named_between_two_large_trees_in_its_place() {
    let dir = dir();
    write_large_tree(dir.path());
    fs::write(dir.path().join("named.txt"), "fish named\n").unwrap();
    let tree = |folder: &str| -> String {
        let files = (0..400).filter(|number| in_large_tree(*number).starts_with(folder));
        files.map(|n| format!("{}:fish {n}\n", in_large_tree(n))).collect()
    };
    let expected = [
        tree("tree/03"),
        "named.txt:fish named\n".to_string(),
        "(standard input):fish typed\n".to_string(),
        tree("tree"),
    ];
    minigrep(&dir)
        .args(["-r", "fish", "tree/03", "named.txt", "-", "tree"])
        .write_stdin("fish typed\n")
        .assert()
        .code(0)
        .stdout(expected.concat());
}

// The output does not go with the number of threads.
#[test]
fn j_leaves_the_output_of_a_large_tree_as_it_is() {
    let dir = dir();
    write_large_tree(dir.path());
    fs::write(dir.path().join("named.txt"), "fish named\n").unwrap();
    let group = |n: usize| {
        let path = in_large_tree(n);
        format!("{path}-1-a bird\n{path}:2:fish {n}\n{path}-3-a bird\n")
    };
    let mut groups: Vec<String> = (0..400).filter(|n| n % 10 == 7).map(group).collect();
    groups.insert(0, "named.txt:1:fish named\n".to_string());
    let counts: String = (0..400).map(|n| format!("{}:1\n", in_large_tree(n))).collect();
    let threads: [&[&str]; 8] = [
        &[],
        &["-j1"],
        &["-j", "2"],
        &["-j3"],
        &["--threads=4"],
        &["--threads", "37"],
        &["-j0"],
        &["-j100000"],
    ];
    for threads in threads {
        minigrep(&dir)
            .args(threads)
            .args(["-rn", "-C", "1", "-e", "fish [0-9]*7$", "-e", "named", "named.txt", "tree"])
            .assert()
            .code(0)
            .stdout(groups.join("--\n"))
            .stderr("");
        minigrep(&dir)
            .args(threads)
            .args(["-rc", "fish", "tree"])
            .assert()
            .code(0)
            .stdout(counts.clone())
            .stderr("");
        minigrep(&dir)
            .args(threads)
            .args(["-r", "cats", "tree"])
            .assert()
            .code(1)
            .stdout("")
            .stderr("");
    }
}

// The threads are counted while the run waits to open its last input, a
// pipe that nothing writes to yet. Every file of the tree has been searched
// by then, and the threads that searched them are there until the run ends.
#[test]
#[cfg(target_os = "linux")]
fn j_sets_how_many_threads_there_are() {
    use std::process::{Command, Stdio};
    use std::sync::mpsc;
    use std::time::Duration;

    use crate::util::minigrep_std;

    let dir = dir();
    write_large_tree(dir.path());
    let pipe = dir.path().join("pipe");
    let made = Command::new("mkfifo").arg(&pipe).status();
    if !made.is_ok_and(|status| status.success()) {
        return;
    }
    let cores = std::thread::available_parallelism().map_or(1, |cores| cores.get());
    let cases: [(&[&str], usize); 10] = [
        (&["-j1"], 1),
        (&["-j", "1"], 1),
        (&["--threads=1"], 1),
        (&["-j4", "-j1"], 1),
        (&["-j2"], 2),
        (&["-j3"], 3),
        (&["-j1", "--threads", "9"], 9),
        (&[], cores),
        (&["-j0"], cores),
        (&["-j1", "-j0"], cores),
    ];
    for (flags, expected) in cases {
        let mut child = minigrep_std(&dir)
            .args(flags)
            .args(["-rl", "fish 39[0-9]", "tree", "pipe"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // Opening a pipe to write waits until it is open to read. It is
        // done on another thread, so that a run that never opens the pipe
        // fails the test and does not hang it.
        let (opened, open) = mpsc::channel();
        let path = pipe.clone();
        std::thread::spawn(move || opened.send(fs::OpenOptions::new().write(true).open(path)));
        let Ok(writer) = open.recv_timeout(Duration::from_secs(60)) else {
            child.kill().unwrap();
            // Lets the thread that waits go.
            drop(fs::File::open(&pipe));
            panic!("{flags:?}: the run did not come to its last input");
        };
        let threads = fs::read_dir(format!("/proc/{}/task", child.id())).unwrap().count();
        drop(writer);
        let output = child.wait_with_output().unwrap();
        assert_eq!(threads, expected, "{flags:?}");
        assert_eq!(output.status.code(), Some(0), "{flags:?}");
        let found: String = (390..400).map(|n| format!("{}\n", in_large_tree(n))).collect();
        assert_eq!(String::from_utf8_lossy(&output.stdout), found, "{flags:?}");
        assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{flags:?}");
    }
}

#[test]
fn j_without_r_changes_nothing() {
    let dir = dir();
    write_tree(dir.path(), &[("a.txt", "one fish\n"), ("b.txt", "red fish\n")]);
    for threads in ["-j1", "-j3", "-j0"] {
        minigrep(&dir)
            .args([threads, "fish", "a.txt", "b.txt"])
            .assert()
            .code(0)
            .stdout("a.txt:one fish\nb.txt:red fish\n")
            .stderr("");
    }
}

#[test]
fn j_that_is_not_a_number_of_threads_is_wrong_usage() {
    let dir = dir();
    write_tree(dir.path(), &[("tree/a.txt", "one fish\n")]);
    for value in ["x", "1x", "", "1.5", "-1"] {
        minigrep(&dir)
            .args(["-r", "-j", value, "fish", "tree"])
            .assert()
            .code(2)
            .stdout("")
            .stderr(format!(
                "minigrep: invalid value '{value}' for '--threads <NUM>': \
                 not a number of threads; try 'minigrep --help'\n"
            ));
    }
    // A `=` right after `-j` is part of the value, as after any short
    // option.
    minigrep(&dir)
        .args(["-r", "-j=2", "fish", "tree"])
        .assert()
        .code(2)
        .stdout("")
        .stderr(
            "minigrep: invalid value '=2' for '--threads <NUM>': \
             not a number of threads; try 'minigrep --help'\n",
        );
    minigrep(&dir)
        .args(["-r", "--threads=2", "fish", "tree"])
        .assert()
        .success()
        .stdout("tree/a.txt:one fish\n")
        .stderr("");
    minigrep(&dir)
        .args(["-r", "fish", "tree", "-j"])
        .assert()
        .code(2)
        .stdout("")
        .stderr(
            "minigrep: a value is required for '--threads <NUM>' but none was supplied; \
             try 'minigrep --help'\n",
        );
}

#[test]
fn r_with_one_file_prints_no_file_name() {
    let dir = dir();
    write_tree(dir.path(), &[("tree/a.txt", "one fish\n")]);
    minigrep(&dir)
        .args(["-r", "fish", "tree/a.txt"])
        .assert()
        .success()
        .stdout("one fish\n")
        .stderr("");
}

// As in grep: a folder stands for several files, however many it holds.
#[test]
fn r_names_the_file_of_a_folder_that_holds_only_one() {
    let dir = dir();
    write_tree(dir.path(), &[("tree/a.txt", "one fish\ntwo birds\n")]);
    let cases: [(&[&str], &str); 4] = [
        (&[], "tree/a.txt:one fish\n"),
        (&["-n"], "tree/a.txt:1:one fish\n"),
        (&["-c"], "tree/a.txt:1\n"),
        (&["-v"], "tree/a.txt:two birds\n"),
    ];
    for (flags, expected) in cases {
        minigrep(&dir)
            .args(flags)
            .args(["-r", "fish", "tree"])
            .assert()
            .success()
            .stdout(expected)
            .stderr("");
    }
}

#[test]
fn r_prints_each_path_as_the_folder_was_given_with_the_way_down_added() {
    let dir = dir();
    write_tree(dir.path(), &[("tree/sub/a.txt", "one fish\n")]);
    let cases = [
        ("tree", "tree/sub/a.txt:one fish\n"),
        ("tree/", "tree/sub/a.txt:one fish\n"),
        ("./tree", "./tree/sub/a.txt:one fish\n"),
        ("tree/sub", "tree/sub/a.txt:one fish\n"),
        ("tree/sub/..", "tree/sub/../sub/a.txt:one fish\n"),
        (".", "./tree/sub/a.txt:one fish\n"),
    ];
    for (folder, expected) in cases {
        minigrep(&dir)
            .args(["-r", "fish", folder])
            .assert()
            .success()
            .stdout(expected)
            .stderr("");
    }
    let absolute = dir.path().join("tree");
    minigrep(&dir)
        .args(["-r", "fish"])
        .arg(&absolute)
        .assert()
        .success()
        .stdout(format!("{}/sub/a.txt:one fish\n", absolute.display()))
        .stderr("");
}

#[test]
fn r_prints_slashes_in_a_row_at_the_end_of_a_folder_as_one() {
    let dir = dir();
    write_tree(dir.path(), &[("tree/sub/a.txt", "one fish\n")]);
    let cases = [
        ("tree//", "tree/sub/a.txt:one fish\n"),
        ("tree///", "tree/sub/a.txt:one fish\n"),
        ("./tree//", "./tree/sub/a.txt:one fish\n"),
        ("tree/sub//", "tree/sub/a.txt:one fish\n"),
        (".//", "./tree/sub/a.txt:one fish\n"),
        (".///", "./tree/sub/a.txt:one fish\n"),
        ("tree/.//", "tree/./sub/a.txt:one fish\n"),
        // As in grep, slashes in a row anywhere else are printed.
        ("tree//sub", "tree//sub/a.txt:one fish\n"),
        ("tree//sub//", "tree//sub/a.txt:one fish\n"),
    ];
    for (folder, expected) in cases {
        minigrep(&dir)
            .args(["-r", "fish", folder])
            .assert()
            .success()
            .stdout(expected)
            .stderr("");
    }
    // In every kind of output, and with other paths before and after.
    minigrep(&dir)
        .args(["-rl", "fish", "tree//"])
        .assert()
        .success()
        .stdout("tree/sub/a.txt\n")
        .stderr("");
    minigrep(&dir)
        .args(["-rc", "fish", "tree/sub/a.txt", "tree//", "tree"])
        .assert()
        .success()
        .stdout("tree/sub/a.txt:1\ntree/sub/a.txt:1\ntree/sub/a.txt:1\n")
        .stderr("");
    let absolute = dir.path().join("tree");
    minigrep(&dir)
        .args(["-r", "fish"])
        .arg(format!("{}//", absolute.display()))
        .assert()
        .success()
        .stdout(format!("{}/sub/a.txt:one fish\n", absolute.display()))
        .stderr("");
    // A path that is named in a message is as it was given: without `-r`,
    // and one that is no folder.
    minigrep(&dir)
        .args(["fish", "tree//"])
        .assert()
        .code(2)
        .stdout("")
        .stderr("minigrep: tree//: Is a directory\n");
    minigrep(&dir)
        .args(["-r", "fish", "none//"])
        .assert()
        .code(2)
        .stdout("")
        .stderr("minigrep: none//: No such file or directory\n");
}

#[test]
fn r_searches_files_folders_and_standard_input_in_the_order_given() {
    let dir = dir();
    write_tree(
        dir.path(),
        &[
            ("b/2.txt", "b2 fish\n"),
            ("b/1.txt", "b1 fish\n"),
            ("a/1.txt", "a1 fish\n"),
            ("z.txt", "z fish\n"),
        ],
    );
    minigrep(&dir)
        .args(["-r", "fish", "z.txt", "b", "-", "a", "b/2.txt", "b"])
        .write_stdin("piped fish\n")
        .assert()
        .success()
        .stdout(
            "z.txt:z fish\n\
             b/1.txt:b1 fish\n\
             b/2.txt:b2 fish\n\
             (standard input):piped fish\n\
             a/1.txt:a1 fish\n\
             b/2.txt:b2 fish\n\
             b/1.txt:b1 fish\n\
             b/2.txt:b2 fish\n",
        )
        .stderr("");
}

// As in grep. Standard input is not read, and the paths have no `./`.
#[test]
fn r_with_no_path_searches_the_working_directory() {
    let dir = dir();
    write_tree(
        dir.path(),
        &[("sub/b.txt", "red fish\n"), ("a.txt", "one fish\n")],
    );
    minigrep(&dir)
        .args(["-r", "fish"])
        .write_stdin("piped fish\n")
        .assert()
        .success()
        .stdout("a.txt:one fish\nsub/b.txt:red fish\n")
        .stderr("");
    minigrep(&dir)
        .args(["-r", "-e", "one", "-e", "red"])
        .assert()
        .success()
        .stdout("a.txt:one fish\nsub/b.txt:red fish\n")
        .stderr("");
}

#[test]
fn r_with_no_path_names_a_single_file_too() {
    let dir = dir();
    write_tree(dir.path(), &[("a.txt", "one fish\n")]);
    minigrep(&dir)
        .args(["-r", "fish"])
        .assert()
        .success()
        .stdout("a.txt:one fish\n")
        .stderr("");
}

// Only `-` on the command line is standard input.
#[test]
fn r_searches_a_file_named_dash_that_it_finds_in_a_folder() {
    let dir = dir();
    write_tree(dir.path(), &[("-", "dash fish\n"), ("sub/-", "sub fish\n")]);
    minigrep(&dir)
        .args(["-r", "fish"])
        .write_stdin("piped fish\n")
        .assert()
        .success()
        .stdout("-:dash fish\nsub/-:sub fish\n")
        .stderr("");
}

#[test]
fn without_r_no_path_is_still_standard_input() {
    let dir = dir();
    write_tree(dir.path(), &[("a.txt", "one fish\n")]);
    minigrep(&dir)
        .arg("fish")
        .write_stdin("piped fish\n")
        .assert()
        .success()
        .stdout("piped fish\n")
        .stderr("");
}

#[test]
fn r_works_with_each_output_mode() {
    let dir = dir();
    write_tree(
        dir.path(),
        &[
            ("tree/sub/b.txt", "three cats\n"),
            ("tree/sub/c.txt", "two birds\nRED FISH\n"),
            ("tree/a.txt", "one fish\ntwo birds\n"),
        ],
    );
    let cases: [(&[&str], &str); 7] = [
        (&["-n"], "tree/a.txt:1:one fish\n"),
        (&["-i"], "tree/a.txt:one fish\ntree/sub/c.txt:RED FISH\n"),
        (&["-c"], "tree/a.txt:1\ntree/sub/b.txt:0\ntree/sub/c.txt:0\n"),
        (&["-l"], "tree/a.txt\n"),
        (&["-il"], "tree/a.txt\ntree/sub/c.txt\n"),
        (&["-q"], ""),
        (
            &["-v"],
            "tree/a.txt:two birds\n\
             tree/sub/b.txt:three cats\n\
             tree/sub/c.txt:two birds\n\
             tree/sub/c.txt:RED FISH\n",
        ),
    ];
    for (flags, expected) in cases {
        minigrep(&dir)
            .args(flags)
            .args(["-r", "fish", "tree"])
            .assert()
            .success()
            .stdout(expected)
            .stderr("");
    }
}

#[test]
fn r_exits_1_when_no_file_under_the_folder_matches() {
    let dir = dir();
    write_tree(dir.path(), &[("tree/sub/a.txt", "three cats\n")]);
    fs::create_dir(dir.path().join("empty")).unwrap();
    for folder in ["tree", "empty"] {
        minigrep(&dir)
            .args(["-r", "fish", folder])
            .assert()
            .code(1)
            .stdout("")
            .stderr("");
    }
    // A folder has no count of its own.
    minigrep(&dir)
        .args(["-rc", "fish", "empty"])
        .assert()
        .code(1)
        .stdout("")
        .stderr("");
}

#[test]
fn r_reports_a_path_that_does_not_exist_and_searches_the_others() {
    let dir = dir();
    write_tree(dir.path(), &[("tree/a.txt", "one fish\n")]);
    minigrep(&dir)
        .args(["-r", "fish", "missing", "tree"])
        .assert()
        .code(2)
        .stdout("tree/a.txt:one fish\n")
        .stderr("minigrep: missing: No such file or directory\n");
}

#[test]
#[cfg(unix)]
fn r_reports_a_folder_that_cannot_be_read_and_searches_the_others() {
    let dir = dir();
    write_tree(
        dir.path(),
        &[
            ("tree/a.txt", "one fish\n"),
            ("tree/locked/b.txt", "locked fish\n"),
            ("tree/z.txt", "last fish\n"),
        ],
    );
    let locked = Locked::new(dir.path().join("tree/locked"));
    if locked.keeps_readers_out() {
        let cases: [(&[&str], &str); 3] = [
            (&[], "tree/a.txt:one fish\ntree/z.txt:last fish\n"),
            (&["-c"], "tree/a.txt:1\ntree/z.txt:1\n"),
            (&["-l"], "tree/a.txt\ntree/z.txt\n"),
        ];
        for (flags, expected) in cases {
            minigrep(&dir)
                .args(flags)
                .args(["-r", "fish", "tree"])
                .assert()
                .code(2)
                .stdout(expected)
                .stderr("minigrep: tree/locked: Permission denied\n");
        }
        // The folder that was named, too.
        minigrep(&dir)
            .args(["-r", "fish", "tree/locked", "tree/a.txt"])
            .assert()
            .code(2)
            .stdout("tree/a.txt:one fish\n")
            .stderr("minigrep: tree/locked: Permission denied\n");
        // As in grep, slashes in a row at the end of a folder are one in
        // the name of what is under it, and are all there in its own.
        minigrep(&dir)
            .args(["-r", "fish", "tree//"])
            .assert()
            .code(2)
            .stdout("tree/a.txt:one fish\ntree/z.txt:last fish\n")
            .stderr("minigrep: tree/locked: Permission denied\n");
        minigrep(&dir)
            .args(["-r", "fish", "tree/locked//"])
            .assert()
            .code(2)
            .stdout("")
            .stderr("minigrep: tree/locked//: Permission denied\n");
    }
}

#[test]
#[cfg(unix)]
fn r_reports_a_file_that_cannot_be_read_and_searches_the_others() {
    let dir = dir();
    write_tree(
        dir.path(),
        &[
            ("tree/a.txt", "one fish\n"),
            ("tree/sub/locked.txt", "locked fish\n"),
            ("tree/z.txt", "last fish\n"),
        ],
    );
    let locked = Locked::new(dir.path().join("tree/sub/locked.txt"));
    if locked.keeps_readers_out() {
        minigrep(&dir)
            .args(["-r", "fish", "tree"])
            .assert()
            .code(2)
            .stdout("tree/a.txt:one fish\ntree/z.txt:last fish\n")
            .stderr("minigrep: tree/sub/locked.txt: Permission denied\n");
    }
}

// The run ends at the first selected line, so what comes after it is not
// looked at and cannot fail.
#[test]
#[cfg(unix)]
fn r_with_q_does_not_go_on_after_the_first_match() {
    let dir = dir();
    write_tree(
        dir.path(),
        &[
            ("tree/a.txt", "one fish\n"),
            ("tree/b.txt", "locked fish\n"),
            ("tree/locked/c.txt", "locked fish\n"),
        ],
    );
    let _file = Locked::new(dir.path().join("tree/b.txt"));
    let _folder = Locked::new(dir.path().join("tree/locked"));
    minigrep(&dir)
        .args(["-rq", "fish", "tree", "missing"])
        .assert()
        .code(0)
        .stdout("")
        .stderr("");
}

#[test]
#[cfg(unix)]
fn r_follows_a_symlink_given_on_the_command_line() {
    use std::os::unix::fs::symlink;

    let dir = dir();
    write_tree(
        dir.path(),
        &[("tree/a.txt", "one fish\n"), ("tree/sub/b.txt", "red fish\n")],
    );
    symlink("tree", dir.path().join("folder-link")).unwrap();
    symlink("tree/a.txt", dir.path().join("file-link")).unwrap();
    minigrep(&dir)
        .args(["-r", "fish", "folder-link"])
        .assert()
        .success()
        .stdout("folder-link/a.txt:one fish\nfolder-link/sub/b.txt:red fish\n")
        .stderr("");
    minigrep(&dir)
        .args(["-r", "fish", "file-link", "folder-link/"])
        .assert()
        .success()
        .stdout(
            "file-link:one fish\n\
             folder-link/a.txt:one fish\n\
             folder-link/sub/b.txt:red fish\n",
        )
        .stderr("");
}

// A link found on the way is passed over without a word, whatever it points
// at: a file, a folder, a folder further up, which would be a loop, or
// nothing.
#[test]
#[cfg(unix)]
fn r_does_not_follow_a_symlink_it_finds_in_a_folder() {
    use std::os::unix::fs::symlink;

    let dir = dir();
    write_tree(
        dir.path(),
        &[
            ("tree/a.txt", "one fish\n"),
            ("tree/sub/b.txt", "red fish\n"),
            ("outside/c.txt", "outside fish\n"),
        ],
    );
    let tree = dir.path().join("tree");
    symlink("a.txt", tree.join("file-link")).unwrap();
    symlink("../outside/c.txt", tree.join("outside-file-link")).unwrap();
    symlink("sub", tree.join("folder-link")).unwrap();
    symlink("../outside", tree.join("outside-folder-link")).unwrap();
    symlink("..", tree.join("sub/up-link")).unwrap();
    symlink("nowhere", tree.join("broken-link")).unwrap();
    let cases: [(&[&str], &str); 3] = [
        (&[], "tree/a.txt:one fish\ntree/sub/b.txt:red fish\n"),
        (&["-c"], "tree/a.txt:1\ntree/sub/b.txt:1\n"),
        (&["-l"], "tree/a.txt\ntree/sub/b.txt\n"),
    ];
    for (flags, expected) in cases {
        minigrep(&dir)
            .args(flags)
            .args(["-r", "fish", "tree"])
            .assert()
            .success()
            .stdout(expected)
            .stderr("");
    }
    // Nothing but links to files that match: nothing is searched.
    fs::create_dir(dir.path().join("links")).unwrap();
    symlink("../tree/a.txt", dir.path().join("links/a")).unwrap();
    minigrep(&dir)
        .args(["-r", "fish", "links"])
        .assert()
        .code(1)
        .stdout("")
        .stderr("");
}

#[test]
#[cfg(unix)]
fn r_reports_a_symlink_on_the_command_line_that_points_at_nothing() {
    use std::os::unix::fs::symlink;

    let dir = dir();
    write_tree(dir.path(), &[("tree/a.txt", "one fish\n")]);
    symlink("nowhere", dir.path().join("broken-link")).unwrap();
    minigrep(&dir)
        .args(["-r", "fish", "broken-link", "tree"])
        .assert()
        .code(2)
        .stdout("tree/a.txt:one fish\n")
        .stderr("minigrep: broken-link: No such file or directory\n");
}

// A socket stands for everything that is not a file, a folder or a link. If
// it were opened like a file, that would fail and be reported.
#[test]
#[cfg(unix)]
fn r_passes_over_what_is_not_a_regular_file() {
    use std::os::unix::net::UnixListener;

    let dir = dir();
    write_tree(dir.path(), &[("t/a.txt", "one fish\n")]);
    let _socket = UnixListener::bind(dir.path().join("t/s")).unwrap();
    minigrep(&dir)
        .args(["-r", "fish", "t"])
        .assert()
        .success()
        .stdout("t/a.txt:one fish\n")
        .stderr("");
    // Named on the command line it is opened, as any path is.
    minigrep(&dir)
        .args(["-r", "fish", "t/s"])
        .assert()
        .code(2)
        .stdout("")
        .stderr("minigrep: t/s: No such device or address\n");
}

// Linux file names are any bytes. Other systems may refuse these.
#[test]
#[cfg(target_os = "linux")]
fn r_prints_paths_that_are_not_utf8_exactly() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let dir = dir();
    let folder = dir.path().join(OsStr::from_bytes(b"tr\xe9e"));
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join(OsStr::from_bytes(b"caf\xe9.txt")), "one fish\n").unwrap();
    fs::write(folder.join("b.txt"), "red fish\n").unwrap();
    let output = minigrep(&dir)
        .args(["-r", "fish"])
        .arg(OsStr::from_bytes(b"tr\xe9e"))
        .output()
        .unwrap();
    assert_eq!(output.stderr, b"");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        output.stdout,
        b"tr\xe9e/b.txt:red fish\ntr\xe9e/caf\xe9.txt:one fish\n"
    );
}

// `minigrep -r fish . > found.txt` would find its own output in `found.txt`
// and write it there again, for as long as there is room on the disk.
#[test]
#[cfg(unix)]
fn r_does_not_search_the_file_its_output_goes_to() {
    use crate::util::minigrep_std;

    let dir = dir();
    write_tree(
        dir.path(),
        &[("a.txt", "one fish\n"), ("sub/z.txt", "last fish\n")],
    );
    let found = dir.path().join("found.txt");
    for (args, expected, stderr) in [
        (
            &["-r", "fish"][..],
            "a.txt:one fish\nsub/z.txt:last fish\n",
            "minigrep: found.txt: input file is also the output\n",
        ),
        (
            &["-r", "fish", "."],
            "./a.txt:one fish\n./sub/z.txt:last fish\n",
            "minigrep: ./found.txt: input file is also the output\n",
        ),
    ] {
        // Something for the search to find there, and to be added to.
        fs::write(&found, "old fish\n").unwrap();
        let stdout = fs::OpenOptions::new().append(true).open(&found).unwrap();
        let output = minigrep_std(&dir)
            .args(args)
            .stdout(stdout)
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stderr), stderr, "{args:?}");
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert_eq!(
            fs::read_to_string(&found).unwrap(),
            format!("old fish\n{expected}"),
            "{args:?}"
        );
    }
}
