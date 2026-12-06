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

// As in grep. Only printed lines are held back: a count or a file name
// written to the file cannot be found in it again and again.
#[test]
#[cfg(unix)]
fn file_that_the_output_goes_to_is_reported_and_not_searched() {
    use crate::util::minigrep_std;

    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    let out = dir.path().join("out.txt");
    let reported = "minigrep: out.txt: input file is also the output\n";
    let cases: [(&[&str], &str, &str, i32); 5] = [
        (&[], "a.txt:one fish\n", reported, 2),
        (&["-n"], "a.txt:1:one fish\n", reported, 2),
        (&["-v"], "", reported, 2),
        (&["-c"], "a.txt:1\nout.txt:1\n", "", 0),
        (&["-l"], "a.txt\nout.txt\n", "", 0),
    ];
    for (flags, written, stderr, code) in cases {
        fs::write(&out, "old fish\n").unwrap();
        let stdout = fs::OpenOptions::new().append(true).open(&out).unwrap();
        let output = minigrep_std(&dir)
            .args(flags)
            .args(["fish", "a.txt", "out.txt"])
            .stdout(stdout)
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stderr), stderr, "{flags:?}");
        assert_eq!(output.status.code(), Some(code), "{flags:?}");
        assert_eq!(
            fs::read_to_string(&out).unwrap(),
            format!("old fish\n{written}"),
            "{flags:?}"
        );
    }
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

// Before any input is read, like an invalid pattern, and with `-r` or
// without.
#[test]
fn invalid_glob_is_named_with_its_flag_and_the_reason() {
    let dir = dir();
    fs::create_dir(dir.path().join("tree")).unwrap();
    fs::write(dir.path().join("tree/a.txt"), "one fish\n").unwrap();
    let no_slash = "a glob is tried on the name of a file, which has no '/'";
    let cases = [
        ("--include=[ab", "'[ab' for --include: unclosed character class; missing ']'"),
        ("--exclude=[ab", "'[ab' for --exclude: unclosed character class; missing ']'"),
        ("--include=", "'' for --include: an empty glob matches no file name"),
        ("--exclude=src/*.rs", &format!("'src/*.rs' for --exclude: {no_slash}")),
        ("--include=a\n[", "'a\\n[' for --include: unclosed character class; missing ']'"),
    ];
    for (flag, problem) in cases {
        for paths in [&["-r", "tree"][..], &["tree/a.txt"], &["missing.txt"], &[]] {
            minigrep(&dir)
                .args(["fish", flag])
                .args(paths)
                .write_stdin("piped fish\n")
                .assert()
                .code(2)
                .stdout("")
                .stderr(format!("minigrep: invalid glob {problem}\n"));
        }
    }
    // The pattern is looked at first.
    minigrep(&dir)
        .args(["fi(sh", "--include=[ab", "-r", "tree"])
        .assert()
        .code(2)
        .stdout("")
        .stderr("minigrep: invalid pattern 'fi(sh' at character 3: unclosed group\n");
}

#[test]
fn invalid_pattern_is_named_with_the_place_and_the_reason() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    let cases = [
        ("a(", "'a(' at character 2: unclosed group"),
        ("[abc", "'[abc' at character 1: unclosed character class"),
        ("a{2", "'a{2' at characters 2-3: unclosed counted repetition"),
        (r"\1", r"'\1' at characters 1-2: backreferences are not supported"),
        ("fi(sh", "'fi(sh' at character 3: unclosed group"),
        ("(?i", "'(?i' at the end: expected flag but got end of regex"),
    ];
    for (pattern, message) in cases {
        minigrep(&dir)
            .args([pattern, "a.txt"])
            .assert()
            .code(2)
            .stdout("")
            .stderr(format!("minigrep: invalid pattern {message}\n"));
    }
}

#[test]
fn invalid_pattern_is_reported_without_reading_any_input() {
    let dir = dir();
    for flags in [&[][..], &["-i"], &["-v"], &["-c"], &["-l"], &["-q"], &["-n"]] {
        minigrep(&dir)
            .args(flags)
            .args(["a(", "missing.txt", "-"])
            .write_stdin("a(\n")
            .assert()
            .code(2)
            .stdout("")
            .stderr("minigrep: invalid pattern 'a(' at character 2: unclosed group\n");
    }
}

#[test]
fn invalid_pattern_with_a_control_character_stays_on_one_line() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    minigrep(&dir)
        .args(["fi\t\r(sh", "a.txt"])
        .assert()
        .code(2)
        .stdout("")
        .stderr("minigrep: invalid pattern 'fi\\t\\r(sh' at character 5: unclosed group\n");
}

#[test]
fn invalid_pattern_among_several_is_named_with_its_line_and_the_place() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    let cases = [
        ("fish\nbi(rd\ncat", "'bi(rd' on line 2 at character 3: unclosed group"),
        ("fi(sh\nbi(rd", "'fi(sh' on line 1 at character 3: unclosed group"),
        ("fish\n\n[abc", "'[abc' on line 3 at character 1: unclosed character class"),
        ("fish\n(?i", "'(?i' on line 2 at the end: expected flag but got end of regex"),
        (
            "fish\na{1000}{1000}{1000}",
            "'a{1000}{1000}{1000}' on line 2: the compiled regex is larger than 10485760 bytes",
        ),
    ];
    for (patterns, message) in cases {
        minigrep(&dir)
            .args([patterns, "a.txt"])
            .assert()
            .code(2)
            .stdout("")
            .stderr(format!("minigrep: invalid pattern {message}\n"));
    }
}

#[test]
fn invalid_pattern_among_several_e_is_named_with_which_e_it_is() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    let cases: &[(&[&str], &str)] = &[
        (
            &["-e", "fi(sh", "-e", "bird"],
            "'fi(sh' in the 1st -e at character 3: unclosed group",
        ),
        (
            &["-e", "fish", "-e", "bi(rd"],
            "'bi(rd' in the 2nd -e at character 3: unclosed group",
        ),
        (
            &["-e", "fish", "-e", "bird", "-e", "[abc"],
            "'[abc' in the 3rd -e at character 1: unclosed character class",
        ),
        (
            &["-e", "fish", "-e", "bird\nc(at", "-e", "dog"],
            "'c(at' in the 2nd -e on line 2 at character 2: unclosed group",
        ),
        (
            &["-e", "a(", "-e", "b("],
            "'a(' in the 1st -e at character 2: unclosed group",
        ),
        (
            &["-e", "fish", "-e", "a{1000}{1000}{1000}"],
            "'a{1000}{1000}{1000}' in the 2nd -e: \
             the compiled regex is larger than 10485760 bytes",
        ),
        // One `-e` needs no number.
        (&["-e", "fi(sh"], "'fi(sh' at character 3: unclosed group"),
        (
            &["-e", "fish\nbi(rd"],
            "'bi(rd' on line 2 at character 3: unclosed group",
        ),
    ];
    for &(args, message) in cases {
        minigrep(&dir)
            .args(args)
            .arg("a.txt")
            .assert()
            .code(2)
            .stdout("")
            .stderr(format!("minigrep: invalid pattern {message}\n"));
    }
}

#[test]
fn which_e_is_said_the_way_it_is_spoken() {
    let dir = dir();
    let cases = [
        (4, "4th"),
        (11, "11th"),
        (12, "12th"),
        (13, "13th"),
        (21, "21st"),
        (22, "22nd"),
        (23, "23rd"),
        (101, "101st"),
        (111, "111th"),
    ];
    for (number, said) in cases {
        let mut cmd = minigrep(&dir);
        for _ in 1..number {
            cmd.args(["-e", "fish"]);
        }
        cmd.args(["-e", "a("])
            .assert()
            .code(2)
            .stdout("")
            .stderr(format!(
                "minigrep: invalid pattern 'a(' in the {said} -e at character 2: unclosed group\n"
            ));
    }
}

#[test]
fn e_without_a_pattern_is_one_line_that_points_at_help() {
    let dir = dir();
    minigrep(&dir)
        .args(["-e", "fish", "a.txt", "-e"])
        .assert()
        .code(2)
        .stdout("")
        .stderr(
            "minigrep: a value is required for '--regexp <PATTERN>' but none was supplied; \
             try 'minigrep --help'\n",
        );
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
        .stderr("minigrep: invalid pattern 'fi\u{fffd}sh' at character 3: not valid UTF-8\n");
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
