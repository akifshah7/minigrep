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
fn missing_file_argument_is_one_line_that_points_at_help() {
    let dir = dir();
    minigrep(&dir)
        .arg("fish")
        .assert()
        .code(2)
        .stdout("")
        .stderr("minigrep: missing argument <FILE>; try 'minigrep --help'\n");
}

#[test]
fn no_arguments_is_one_line_that_points_at_help() {
    let dir = dir();
    minigrep(&dir)
        .assert()
        .code(2)
        .stdout("")
        .stderr("minigrep: missing arguments <PATTERN> <FILE>; try 'minigrep --help'\n");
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
fn extra_argument_is_named() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    minigrep(&dir)
        .args(["fish", "a.txt", "b.txt"])
        .assert()
        .code(2)
        .stdout("")
        .stderr("minigrep: unexpected argument 'b.txt' found; try 'minigrep --help'\n");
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
