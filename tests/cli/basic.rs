use std::fs;

use predicates::str::contains;

use crate::util::{dir, minigrep, minigrep_std};

#[test]
fn prints_the_lines_of_a_file_that_match() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\ntwo birds\nred fish\n").unwrap();
    minigrep(&dir)
        .args(["fi.h$", "a.txt"])
        .assert()
        .success()
        .stdout("one fish\nred fish\n")
        .stderr("");
}

#[test]
fn exit_code_0_when_something_matched() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\ntwo birds\n").unwrap();
    minigrep(&dir).args(["fish", "a.txt"]).assert().code(0);
}

#[test]
fn exit_code_1_when_nothing_matched() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\ntwo birds\n").unwrap();
    minigrep(&dir)
        .args(["cat", "a.txt"])
        .assert()
        .code(1)
        .stdout("")
        .stderr("");
}

#[test]
fn exit_code_2_when_the_file_does_not_exist() {
    let dir = dir();
    minigrep(&dir)
        .args(["fish", "missing.txt"])
        .assert()
        .code(2)
        .stdout("");
}

// Opening a folder works on Unix and the first read fails, so this covers an
// error that happens after the search has started.
#[test]
fn exit_code_2_when_the_file_cannot_be_read() {
    let dir = dir();
    fs::create_dir(dir.path().join("folder")).unwrap();
    minigrep(&dir)
        .args(["fish", "folder"])
        .assert()
        .code(2)
        .stdout("");
}

#[test]
fn exit_code_2_for_an_invalid_pattern() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    minigrep(&dir)
        .args(["fi(sh", "a.txt"])
        .assert()
        .code(2)
        .stdout("");
}

#[test]
fn exit_code_2_for_wrong_usage() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    minigrep(&dir).assert().code(2).stdout("");
    minigrep(&dir).arg("fish").assert().code(2).stdout("");
    minigrep(&dir)
        .args(["--no-such-flag", "fish", "a.txt"])
        .assert()
        .code(2)
        .stdout("");
}

#[test]
fn help_prints_the_usage_and_every_flag_on_stdout() {
    let dir = dir();
    for flag in ["--help", "-h"] {
        minigrep(&dir)
            .arg(flag)
            .assert()
            .code(0)
            .stderr("")
            .stdout(contains("Usage: minigrep [OPTIONS] <PATTERN> <FILE>"))
            .stdout(contains("-i, --ignore-case"))
            .stdout(contains("-n, --line-number"))
            .stdout(contains("-h, --help"));
    }
}

#[test]
fn closed_output_pipe_ends_the_run_quietly() {
    use std::io::{BufRead, BufReader, Read};
    use std::process::Stdio;

    // Far more output than a pipe holds, so minigrep is still writing when the
    // reader goes away.
    let dir = dir();
    let lines: String = (0..100_000).map(|n| format!("fish number {n}\n")).collect();
    fs::write(dir.path().join("big.txt"), lines).unwrap();

    let mut child = minigrep_std(&dir)
        .args(["fish", "big.txt"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut first = String::new();
    stdout.read_line(&mut first).unwrap();
    assert_eq!(first, "fish number 0\n");
    drop(stdout);

    let mut stderr = String::new();
    child.stderr.take().unwrap().read_to_string(&mut stderr).unwrap();
    let status = child.wait().unwrap();
    assert_eq!(stderr, "");
    assert_eq!(status.code(), Some(0));
}

/// Exit codes when stdout or stderr is `/dev/full`, where every write fails.
#[cfg(target_os = "linux")]
mod unwritable_output {
    use std::fs;

    use crate::util::{dev_full, dir, minigrep_std};

    #[test]
    fn exit_code_2_when_a_match_cannot_be_written() {
        let dir = dir();
        fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
        let output = minigrep_std(&dir)
            .args(["fish", "a.txt"])
            .stdout(dev_full())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
    }

    #[test]
    fn exit_code_1_when_nothing_matched_and_nothing_had_to_be_written() {
        let dir = dir();
        fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
        let output = minigrep_std(&dir)
            .args(["cat", "a.txt"])
            .stdout(dev_full())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
    }

    #[test]
    fn exit_code_2_when_the_error_message_cannot_be_written() {
        let dir = dir();
        let status = minigrep_std(&dir)
            .args(["fish", "missing.txt"])
            .stderr(dev_full())
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(2));
    }
}
