//! Every failure prints one line on stderr, `minigrep: ` followed by the file
//! or pattern involved and what went wrong, and nothing on stdout. Wrong usage
//! is one line too, and points at `--help`.
//!
//! The reasons for file errors are the operating system's wording, so those
//! tests are limited to the systems where the wording is known.

use std::fs;

use crate::util::{dir, minigrep};

#[test]
#[cfg(unix)]
fn missing_file_is_named() {
    let dir = dir();
    minigrep(&dir)
        .args(["fish", "missing.txt"])
        .assert()
        .code(2)
        .stdout("")
        .stderr("minigrep: missing.txt: No such file or directory\n");
}

#[test]
#[cfg(unix)]
fn file_that_cannot_be_read_is_named() {
    let dir = dir();
    fs::create_dir(dir.path().join("folder")).unwrap();
    minigrep(&dir)
        .args(["fish", "folder"])
        .assert()
        .code(2)
        .stdout("")
        .stderr("minigrep: folder: Is a directory\n");
}

#[test]
#[cfg(unix)]
fn file_name_with_a_newline_stays_on_one_line() {
    let dir = dir();
    minigrep(&dir)
        .args(["fish", "a\nb.txt"])
        .assert()
        .code(2)
        .stdout("")
        .stderr("minigrep: a\\nb.txt: No such file or directory\n");
}

#[test]
#[cfg(unix)]
fn file_without_read_permission_is_named() {
    let dir = dir();
    if !write_unreadable(&dir.path().join("locked.txt"), "one fish\n") {
        return;
    }
    minigrep(&dir)
        .args(["fish", "locked.txt"])
        .assert()
        .code(2)
        .stdout("")
        .stderr("minigrep: locked.txt: Permission denied\n");
}

#[test]
#[cfg(unix)]
fn empty_file_name_is_reported_as_a_missing_file() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    fs::write(dir.path().join("b.txt"), "red fish\n").unwrap();
    minigrep(&dir)
        .args(["fish", ""])
        .assert()
        .code(2)
        .stdout("")
        .stderr("minigrep: : No such file or directory\n");
    // The files around it are still searched.
    minigrep(&dir)
        .args(["fish", "a.txt", "", "b.txt"])
        .assert()
        .code(2)
        .stdout("a.txt:one fish\nb.txt:red fish\n")
        .stderr("minigrep: : No such file or directory\n");
}

/// The files that cannot be read, with the reason each is reported with:
/// one that does not exist, one without read permission, a folder, and an
/// empty name. The files are created in `dir`.
#[cfg(unix)]
fn unreadable_files(dir: &std::path::Path) -> Vec<(&'static str, &'static str)> {
    fs::create_dir(dir.join("folder")).unwrap();
    let mut files = vec![
        ("missing.txt", "No such file or directory"),
        ("folder", "Is a directory"),
        ("", "No such file or directory"),
    ];
    if write_unreadable(&dir.join("locked.txt"), "locked fish\nlocked birds\n") {
        files.push(("locked.txt", "Permission denied"));
    }
    files
}

/// Writes a file and takes away the permission to read it. Returns false if
/// it can be read all the same, as it can by root.
#[cfg(unix)]
fn write_unreadable(path: &std::path::Path, content: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;

    fs::write(path, content).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o000)).unwrap();
    fs::File::open(path).is_err()
}

/// Flags for every output mode, with what is printed for `a.txt` and `b.txt`
/// as written by the tests below.
#[cfg(unix)]
const MODES: &[(&[&str], &str)] = &[
    (&[], "a.txt:one fish\nb.txt:red fish\n"),
    (&["-n"], "a.txt:1:one fish\nb.txt:1:red fish\n"),
    (&["-c"], "a.txt:1\nb.txt:1\n"),
    (&["-l"], "a.txt\nb.txt\n"),
    (&["-v"], "a.txt:two birds\n"),
    (&["-v", "-n"], "a.txt:2:two birds\n"),
    (&["-v", "-c"], "a.txt:1\nb.txt:0\n"),
    (&["-v", "-l"], "a.txt\n"),
];

#[test]
#[cfg(unix)]
fn file_that_cannot_be_read_gets_the_same_message_in_every_mode() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\ntwo birds\n").unwrap();
    fs::write(dir.path().join("b.txt"), "red fish\n").unwrap();
    for (name, reason) in unreadable_files(dir.path()) {
        for &(flags, others) in MODES {
            // Between two files that can be read: both are still searched.
            minigrep(&dir)
                .args(flags)
                .args(["fish", "a.txt", name, "b.txt"])
                .assert()
                .code(2)
                .stdout(others)
                .stderr(format!("minigrep: {name}: {reason}\n"));
        }
    }
}

#[test]
#[cfg(unix)]
fn file_that_cannot_be_read_prints_nothing_on_stdout_in_any_mode() {
    let dir = dir();
    for (name, reason) in unreadable_files(dir.path()) {
        let quiet: &[&str] = &["-q"];
        for flags in MODES.iter().map(|mode| mode.0).chain([quiet]) {
            minigrep(&dir)
                .args(flags)
                .args(["fish", name])
                .assert()
                .code(2)
                .stdout("")
                .stderr(format!("minigrep: {name}: {reason}\n"));
        }
    }
}

#[test]
#[cfg(unix)]
fn each_file_that_cannot_be_read_gets_its_own_line() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    fs::create_dir(dir.path().join("folder")).unwrap();
    minigrep(&dir)
        .args(["fish", "missing.txt", "a.txt", "folder", "a\nb.txt"])
        .assert()
        .code(2)
        .stdout("a.txt:one fish\n")
        .stderr(
            "minigrep: missing.txt: No such file or directory\n\
             minigrep: folder: Is a directory\n\
             minigrep: a\\nb.txt: No such file or directory\n",
        );
}

// A folder can be opened as standard input on Unix, and reading it fails.
#[test]
#[cfg(unix)]
fn standard_input_that_cannot_be_read_is_named() {
    use crate::util::minigrep_std;

    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    for args in [&["fish"][..], &["fish", "-"]] {
        let output = minigrep_std(&dir)
            .args(args)
            .stdin(fs::File::open(dir.path()).unwrap())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert_eq!(output.stdout, b"", "{args:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            "minigrep: (standard input): Is a directory\n",
            "{args:?}"
        );
    }

    // The files around it are still searched.
    let output = minigrep_std(&dir)
        .args(["fish", "-", "a.txt"])
        .stdin(fs::File::open(dir.path()).unwrap())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(output.stdout, b"a.txt:one fish\n");
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "minigrep: (standard input): Is a directory\n"
    );
}

// On a terminal stdout and stderr are the same place, so the message has to
// come out between the lines of the files before and after it.
#[test]
#[cfg(unix)]
fn message_about_a_file_comes_after_the_lines_of_the_files_before_it() {
    use crate::util::minigrep_std;

    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    fs::write(dir.path().join("b.txt"), "red fish\n").unwrap();
    let log = dir.path().join("log");
    let both = fs::File::create(&log).unwrap();
    let status = minigrep_std(&dir)
        .args(["fish", "a.txt", "missing.txt", "b.txt"])
        .stdout(both.try_clone().unwrap())
        .stderr(both)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(2));
    assert_eq!(
        fs::read_to_string(&log).unwrap(),
        "a.txt:one fish\n\
         minigrep: missing.txt: No such file or directory\n\
         b.txt:red fish\n"
    );
}

#[test]
fn invalid_pattern_is_named_with_the_reason() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    minigrep(&dir)
        .args(["fi(sh", "a.txt"])
        .assert()
        .code(2)
        .stdout("")
        .stderr("minigrep: invalid pattern 'fi(sh': unclosed group\n");
}

#[test]
fn invalid_pattern_with_a_newline_stays_on_one_line() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    minigrep(&dir)
        .args(["fi\n(sh", "a.txt"])
        .assert()
        .code(2)
        .stdout("")
        .stderr("minigrep: invalid pattern 'fi\\n(sh': unclosed group\n");
}

#[test]
fn pattern_too_big_to_compile_is_named() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    minigrep(&dir)
        .args(["a{1000}{1000}{1000}", "a.txt"])
        .assert()
        .code(2)
        .stdout("")
        .stderr(
            "minigrep: invalid pattern 'a{1000}{1000}{1000}': \
             the compiled regex is larger than 10485760 bytes\n",
        );
}

#[test]
#[cfg(unix)]
fn pattern_that_is_not_utf8_is_named() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    minigrep(&dir)
        .arg(OsStr::from_bytes(b"fi\xffsh"))
        .arg("a.txt")
        .assert()
        .code(2)
        .stdout("")
        .stderr("minigrep: invalid pattern 'fi\u{fffd}sh': not valid UTF-8\n");
}

#[test]
fn no_arguments_is_one_line_that_points_at_help() {
    let dir = dir();
    minigrep(&dir)
        .assert()
        .code(2)
        .stdout("")
        .stderr("minigrep: missing argument <PATTERN>; try 'minigrep --help'\n");
}

#[test]
fn unknown_flag_is_named() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    minigrep(&dir)
        .args(["--no-such-flag", "fish", "a.txt"])
        .assert()
        .code(2)
        .stdout("")
        .stderr("minigrep: unexpected argument '--no-such-flag' found; try 'minigrep --help'\n");
}

#[test]
#[cfg(target_os = "linux")]
fn failed_write_to_stdout_is_reported() {
    use crate::util::{dev_full, minigrep_std};

    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    let output = minigrep_std(&dir)
        .args(["fish", "a.txt"])
        .stdout(dev_full())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "minigrep: write error: No space left on device\n"
    );
}
