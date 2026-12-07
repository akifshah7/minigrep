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

/// Runs minigrep with `pattern` on a file that holds `content`, and checks
/// that the lines in `expected` are the ones printed.
fn assert_selects(pattern: &str, content: &str, expected: &str) {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), content).unwrap();
    minigrep(&dir)
        .args([pattern, "a.txt"])
        .assert()
        .success()
        .stdout(expected.to_string())
        .stderr("");
}

#[test]
fn pattern_wildcard_matches_any_one_character() {
    let content = "cat\ncot\nct\ncoat\nc.t\n";
    assert_selects("c.t", content, "cat\ncot\nc.t\n");
    assert_selects(r"c\.t", content, "c.t\n");
}

#[test]
fn pattern_repetition_matches_the_item_before_it_several_times() {
    let content = "ct\ncat\ncaat\ncaaat\n";
    assert_selects("ca*t", content, "ct\ncat\ncaat\ncaaat\n");
    assert_selects("ca+t", content, "cat\ncaat\ncaaat\n");
    assert_selects("ca?t", content, "ct\ncat\n");
    assert_selects("ca{2,3}t", content, "caat\ncaaat\n");
}

#[test]
fn pattern_anchors_match_at_the_ends_of_a_line_and_of_a_word() {
    let content = "cat\nthe cat\ncat nap\nconcat\n";
    assert_selects("^cat", content, "cat\ncat nap\n");
    assert_selects("cat$", content, "cat\nthe cat\nconcat\n");
    assert_selects("^cat$", content, "cat\n");
    assert_selects(r"\bcat\b", content, "cat\nthe cat\ncat nap\n");
}

#[test]
fn pattern_character_class_matches_one_character_of_a_set() {
    let content = "cat\ncot\ncut\nc4t\nc t\n";
    assert_selects("c[ao]t", content, "cat\ncot\n");
    assert_selects("c[^ao]t", content, "cut\nc4t\nc t\n");
    assert_selects("c[p-z]t", content, "cut\n");
    assert_selects(r"c\dt", content, "c4t\n");
    assert_selects("c[[:space:]]t", content, "c t\n");
}

#[test]
fn pattern_alternation_matches_any_one_of_its_branches() {
    let content = "one cat\ntwo dogs\nred fish\n";
    assert_selects("cat|fish", content, "one cat\nred fish\n");
}

#[test]
fn pattern_group_is_one_item_for_alternation_and_repetition() {
    let content = "gray\ngrey\ngruey\nha\nhaha\n";
    assert_selects("gr(a|e)y", content, "gray\ngrey\n");
    assert_selects("^(ha){2}$", content, "haha\n");
}

#[test]
fn pattern_with_newlines_is_several_patterns_and_any_one_can_match() {
    let content = "one fish\ntwo birds\nred fish\nblue cat\n";
    assert_selects("^one\ncat$", content, "one fish\nblue cat\n");
    assert_selects("bird\nfish\nred", content, "one fish\ntwo birds\nred fish\n");
    // As in grep, an empty line is the empty pattern and matches every line.
    assert_selects("cat\n", content, content);
}

// A file many times the size of the read buffer, where nearly every line is
// passed over without being read on its own.
#[test]
fn few_lines_that_match_are_found_in_a_large_file() {
    let dir = dir();
    let mut content = String::new();
    for number in 1..=200_000 {
        match number {
            1 | 70_000 | 70_001 | 200_000 => content.push_str("one fish\n"),
            _ => content.push_str("two birds\n"),
        }
    }
    fs::write(dir.path().join("a.txt"), &content).unwrap();
    minigrep(&dir)
        .args(["-n", "fish", "a.txt"])
        .assert()
        .success()
        .stdout("1:one fish\n70000:one fish\n70001:one fish\n200000:one fish\n")
        .stderr("");
    minigrep(&dir)
        .args(["-c", "-e", "^one", "-e", "cats", "a.txt"])
        .assert()
        .success()
        .stdout("4\n");
    minigrep(&dir)
        .args(["-n", "-C", "1", "-m", "3", "fish$", "-"])
        .write_stdin(content)
        .assert()
        .success()
        .stdout(
            "1:one fish\n2-two birds\n--\n\
             69999-two birds\n70000:one fish\n70001:one fish\n70002-two birds\n",
        );
    minigrep(&dir).args(["cats", "a.txt"]).assert().code(1).stdout("");
}

// The same for a pattern with `^` whose text is on every line of the first
// half of the file and on few of the second. Where it is frequent the lines
// are read one by one, and where it is rare they are passed over.
#[test]
fn few_lines_that_match_an_anchored_pattern_are_found_where_its_text_is_frequent_or_rare() {
    let dir = dir();
    let mut content = String::new();
    for number in 1..=200_000 {
        match number {
            1 | 70_000 | 70_001 | 150_000 | 200_000 => content.push_str("one birds\n"),
            2..=100_000 => content.push_str("two birds\n"),
            _ => content.push_str("red fish\n"),
        }
    }
    fs::write(dir.path().join("a.txt"), &content).unwrap();
    let found = "1:one birds\n70000:one birds\n70001:one birds\n\
                 150000:one birds\n200000:one birds\n";
    for pattern in ["^[a-z]+e birds", "[a-z]+e birds$", "^o[a-z]+ birds$", "^one birds$"] {
        minigrep(&dir)
            .args(["-n", pattern, "a.txt"])
            .assert()
            .success()
            .stdout(found)
            .stderr("");
        minigrep(&dir).args(["-c", pattern, "a.txt"]).assert().success().stdout("5\n");
        minigrep(&dir)
            .args(["-c", "-v", pattern, "a.txt"])
            .assert()
            .success()
            .stdout("199995\n");
    }
    minigrep(&dir)
        .args(["-n", "-C", "1", "-m", "4", "^[a-z]+e birds", "-"])
        .write_stdin(content)
        .assert()
        .success()
        .stdout(
            "1:one birds\n2-two birds\n--\n\
             69999-two birds\n70000:one birds\n70001:one birds\n70002-two birds\n--\n\
             149999-red fish\n150000:one birds\n150001-red fish\n",
        );
    minigrep(&dir).args(["^[a-z]+o birds$", "a.txt"]).assert().success();
    minigrep(&dir).args(["^[a-z]+x birds$", "a.txt"]).assert().code(1).stdout("");
}

#[test]
fn several_files_are_searched_in_the_order_given() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\ntwo birds\n").unwrap();
    fs::write(dir.path().join("b.txt"), "red fish\nblue fish\n").unwrap();
    fs::write(dir.path().join("c.txt"), "no match here\n").unwrap();
    minigrep(&dir)
        .args(["fish", "b.txt", "c.txt", "a.txt"])
        .assert()
        .success()
        .stdout("b.txt:red fish\nb.txt:blue fish\na.txt:one fish\n")
        .stderr("");
}

#[test]
fn file_name_is_printed_only_when_several_files_are_given() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    fs::create_dir(dir.path().join("sub")).unwrap();
    fs::write(dir.path().join("sub/b.txt"), "red fish\n").unwrap();
    minigrep(&dir)
        .args(["fish", "sub/b.txt"])
        .assert()
        .success()
        .stdout("red fish\n");
    // The name is printed the way it was given.
    minigrep(&dir)
        .args(["-n", "fish", "./a.txt", "sub/b.txt"])
        .assert()
        .success()
        .stdout("./a.txt:1:one fish\nsub/b.txt:1:red fish\n");
}

#[test]
fn standard_input_is_searched_when_no_file_is_given() {
    let dir = dir();
    minigrep(&dir)
        .arg("fish")
        .write_stdin("one fish\ntwo birds\nred fish\n")
        .assert()
        .success()
        .stdout("one fish\nred fish\n")
        .stderr("");
    minigrep(&dir)
        .args(["-n", "-i", "FISH"])
        .write_stdin("one fish\ntwo birds\nred fish\n")
        .assert()
        .success()
        .stdout("1:one fish\n3:red fish\n")
        .stderr("");
}

#[test]
fn dash_as_the_file_means_standard_input() {
    let dir = dir();
    for args in [&["fish", "-"][..], &["fish", "--", "-"]] {
        minigrep(&dir)
            .args(args)
            .write_stdin("one fish\ntwo birds\n")
            .assert()
            .success()
            .stdout("one fish\n")
            .stderr("");
    }
}

#[test]
fn standard_input_is_searched_in_its_place_among_the_files() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    fs::write(dir.path().join("b.txt"), "red fish\n").unwrap();
    minigrep(&dir)
        .args(["-n", "fish", "a.txt", "-", "b.txt"])
        .write_stdin("two birds\nblue fish\n")
        .assert()
        .success()
        .stdout("a.txt:1:one fish\n(standard input):2:blue fish\nb.txt:1:red fish\n")
        .stderr("");
}

#[test]
fn file_named_dash_is_searched_when_given_with_its_folder() {
    let dir = dir();
    fs::write(dir.path().join("-"), "one fish\n").unwrap();
    minigrep(&dir)
        .args(["fish", "./-"])
        .write_stdin("red fish\n")
        .assert()
        .success()
        .stdout("one fish\n")
        .stderr("");
}

#[test]
fn exit_code_1_when_nothing_matched_on_standard_input() {
    let dir = dir();
    for args in [&["cat"][..], &["cat", "-"]] {
        minigrep(&dir)
            .args(args)
            .write_stdin("one fish\ntwo birds\n")
            .assert()
            .code(1)
            .stdout("")
            .stderr("");
    }
    minigrep(&dir)
        .arg("fish")
        .write_stdin("")
        .assert()
        .code(1)
        .stdout("")
        .stderr("");
}

#[test]
fn exit_code_0_when_something_matched() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\ntwo birds\n").unwrap();
    minigrep(&dir).args(["fish", "a.txt"]).assert().code(0);
}

#[test]
fn exit_code_0_when_any_of_several_files_matched() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "two birds\n").unwrap();
    fs::write(dir.path().join("b.txt"), "one fish\n").unwrap();
    fs::write(dir.path().join("c.txt"), "three cats\n").unwrap();
    minigrep(&dir)
        .args(["fish", "a.txt", "b.txt", "c.txt"])
        .assert()
        .code(0);
}

#[test]
fn exit_code_1_when_nothing_matched_in_several_files() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "two birds\n").unwrap();
    fs::write(dir.path().join("b.txt"), "one fish\n").unwrap();
    minigrep(&dir)
        .args(["cat", "a.txt", "b.txt"])
        .assert()
        .code(1)
        .stdout("")
        .stderr("");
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
fn exit_code_2_when_one_file_fails_and_the_others_are_searched() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    fs::write(dir.path().join("b.txt"), "red fish\n").unwrap();
    minigrep(&dir)
        .args(["fish", "a.txt", "missing.txt", "b.txt"])
        .assert()
        .code(2)
        .stdout("a.txt:one fish\nb.txt:red fish\n")
        .stderr(contains("missing.txt"));
    // Also when nothing matched in the files that could be read.
    minigrep(&dir)
        .args(["cat", "a.txt", "missing.txt", "b.txt"])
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
            .stdout(contains("Usage: minigrep [OPTIONS] <PATTERN> [FILE]...\n"))
            .stdout(contains("       minigrep [OPTIONS] -e <PATTERN>... [FILE]...\n"))
            .stdout(contains("-A, --after-context <NUM>"))
            .stdout(contains("-B, --before-context <NUM>"))
            .stdout(contains("--color[=<WHEN>]"))
            .stdout(contains("-c, --count"))
            .stdout(contains("-C, --context <NUM>"))
            .stdout(contains("-e, --regexp <PATTERN>"))
            .stdout(contains("-F, --fixed-strings"))
            .stdout(contains("-i, --ignore-case"))
            .stdout(contains("-j, --threads <NUM>"))
            .stdout(contains("-l, --files-with-matches"))
            .stdout(contains("-m, --max-count <NUM>"))
            .stdout(contains("-n, --line-number"))
            .stdout(contains("-o, --only-matching"))
            .stdout(contains("-q, --quiet"))
            .stdout(contains("-v, --invert-match"))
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

// The same for a folder, whose files are searched on several threads.
#[test]
fn closed_output_pipe_ends_the_search_of_a_folder_quietly() {
    use std::io::{BufRead, BufReader, Read};
    use std::process::Stdio;

    let dir = dir();
    fs::create_dir(dir.path().join("tree")).unwrap();
    let lines: String = (0..1000).map(|n| format!("fish number {n}\n")).collect();
    for number in 0..200 {
        fs::write(dir.path().join(format!("tree/{number:03}.txt")), &lines).unwrap();
    }

    let mut child = minigrep_std(&dir)
        .args(["-r", "fish", "tree"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut first = String::new();
    stdout.read_line(&mut first).unwrap();
    assert_eq!(first, "tree/000.txt:fish number 0\n");
    drop(stdout);

    let mut stderr = String::new();
    child.stderr.take().unwrap().read_to_string(&mut stderr).unwrap();
    let status = child.wait().unwrap();
    assert_eq!(stderr, "");
    assert_eq!(status.code(), Some(0));
}

#[test]
fn closed_output_pipe_keeps_exit_code_2_when_a_file_had_failed() {
    use std::io::{BufRead, BufReader, Read};
    use std::process::Stdio;

    let dir = dir();
    let lines: String = (0..100_000).map(|n| format!("fish number {n}\n")).collect();
    fs::write(dir.path().join("big.txt"), lines).unwrap();

    let mut child = minigrep_std(&dir)
        .args(["fish", "missing.txt", "big.txt"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut first = String::new();
    stdout.read_line(&mut first).unwrap();
    assert_eq!(first, "big.txt:fish number 0\n");
    drop(stdout);

    let mut stderr = String::new();
    child.stderr.take().unwrap().read_to_string(&mut stderr).unwrap();
    let status = child.wait().unwrap();
    assert_eq!(stderr.lines().count(), 1, "{stderr}");
    assert!(stderr.contains("missing.txt"), "{stderr}");
    assert_eq!(status.code(), Some(2));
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
    fn exit_code_0_when_a_quiet_run_matched_and_wrote_nothing() {
        let dir = dir();
        fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
        let output = minigrep_std(&dir)
            .args(["-q", "fish", "a.txt"])
            .stdout(dev_full())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(output.stderr, b"");
    }

    // With `-c` there is always a count to write, even when nothing matched.
    #[test]
    fn exit_code_2_when_a_count_of_0_cannot_be_written() {
        let dir = dir();
        fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
        let output = minigrep_std(&dir)
            .args(["-c", "cat", "a.txt"])
            .stdout(dev_full())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            "minigrep: write error: No space left on device\n"
        );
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
