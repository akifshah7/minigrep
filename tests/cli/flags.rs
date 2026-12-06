use std::fs;

use crate::util::{dir, minigrep, minigrep_std};

#[test]
fn n_prints_line_numbers() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\ntwo birds\nred fish\n").unwrap();
    minigrep(&dir)
        .args(["-n", "fish", "a.txt"])
        .assert()
        .success()
        .stdout("1:one fish\n3:red fish\n")
        .stderr("");
}

#[test]
fn i_ignores_case() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "One Fish\ntwo birds\nred FISH\n").unwrap();
    minigrep(&dir)
        .args(["fish", "a.txt"])
        .assert()
        .code(1)
        .stdout("");
    minigrep(&dir)
        .args(["-i", "fish", "a.txt"])
        .assert()
        .success()
        .stdout("One Fish\nred FISH\n")
        .stderr("");
}

#[test]
fn c_prints_the_number_of_matching_lines() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\ntwo birds\nfish fish\n").unwrap();
    for flag in ["-c", "--count"] {
        minigrep(&dir)
            .args([flag, "fish", "a.txt"])
            .assert()
            .success()
            .stdout("2\n")
            .stderr("");
    }
    // The count is of the whole file, so a line number has no meaning.
    minigrep(&dir)
        .args(["-c", "-n", "-i", "FISH", "a.txt"])
        .assert()
        .success()
        .stdout("2\n")
        .stderr("");
}

#[test]
fn c_prints_one_count_for_each_input_with_its_name() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\ntwo birds\nred fish\n").unwrap();
    fs::write(dir.path().join("b.txt"), "three cats\n").unwrap();
    minigrep(&dir)
        .args(["-c", "fish", "b.txt", "-", "a.txt"])
        .write_stdin("blue fish\n")
        .assert()
        .success()
        .stdout("b.txt:0\n(standard input):1\na.txt:2\n")
        .stderr("");
}

#[test]
fn c_counts_standard_input_when_no_file_is_given() {
    let dir = dir();
    minigrep(&dir)
        .args(["-c", "fish"])
        .write_stdin("one fish\ntwo birds\nred fish")
        .assert()
        .success()
        .stdout("2\n")
        .stderr("");
}

#[test]
fn c_prints_0_and_exits_1_when_nothing_matched() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    fs::write(dir.path().join("b.txt"), "").unwrap();
    minigrep(&dir)
        .args(["-c", "cat", "a.txt"])
        .assert()
        .code(1)
        .stdout("0\n")
        .stderr("");
    minigrep(&dir)
        .args(["-c", "cat", "a.txt", "b.txt"])
        .assert()
        .code(1)
        .stdout("a.txt:0\nb.txt:0\n")
        .stderr("");
}

#[test]
#[cfg(unix)]
fn c_prints_no_count_for_a_file_that_cannot_be_read() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    fs::create_dir(dir.path().join("folder")).unwrap();
    minigrep(&dir)
        .args(["-c", "fish", "missing.txt", "folder", "a.txt"])
        .assert()
        .code(2)
        .stdout("a.txt:1\n")
        .stderr(
            "minigrep: missing.txt: No such file or directory\n\
             minigrep: folder: Is a directory\n",
        );
}

#[test]
fn v_prints_the_lines_that_do_not_match() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\ntwo birds\nred fish\nthree cats").unwrap();
    for flag in ["-v", "--invert-match"] {
        minigrep(&dir)
            .args([flag, "fish", "a.txt"])
            .assert()
            .success()
            .stdout("two birds\nthree cats\n")
            .stderr("");
    }
}

#[test]
fn v_with_n_numbers_the_lines_that_do_not_match() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\ntwo birds\nred fish\nthree cats\n").unwrap();
    fs::write(dir.path().join("b.txt"), "blue fish\n").unwrap();
    minigrep(&dir)
        .args(["-v", "-n", "fish", "a.txt"])
        .assert()
        .success()
        .stdout("2:two birds\n4:three cats\n")
        .stderr("");
    minigrep(&dir)
        .args(["-vn", "fish", "b.txt", "a.txt", "-"])
        .write_stdin("fish\n\n")
        .assert()
        .success()
        .stdout("a.txt:2:two birds\na.txt:4:three cats\n(standard input):2:\n")
        .stderr("");
}

#[test]
fn v_with_c_counts_the_lines_that_do_not_match() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\ntwo birds\nred fish\nthree cats\n").unwrap();
    fs::write(dir.path().join("b.txt"), "blue fish\n").unwrap();
    fs::write(dir.path().join("empty.txt"), "").unwrap();
    minigrep(&dir)
        .args(["-v", "-c", "fish", "a.txt"])
        .assert()
        .success()
        .stdout("2\n")
        .stderr("");
    minigrep(&dir)
        .args(["-vc", "fish", "a.txt", "b.txt", "empty.txt"])
        .assert()
        .success()
        .stdout("a.txt:2\nb.txt:0\nempty.txt:0\n")
        .stderr("");
}

#[test]
fn v_with_i_leaves_out_matches_in_any_case() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "One FISH\ntwo birds\n").unwrap();
    minigrep(&dir)
        .args(["-v", "-i", "fish", "a.txt"])
        .assert()
        .success()
        .stdout("two birds\n")
        .stderr("");
}

#[test]
fn v_exits_1_when_every_line_matches() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\nred fish\n").unwrap();
    fs::write(dir.path().join("empty.txt"), "").unwrap();
    for file in ["a.txt", "empty.txt"] {
        minigrep(&dir)
            .args(["-v", "fish", file])
            .assert()
            .code(1)
            .stdout("")
            .stderr("");
    }
    minigrep(&dir)
        .args(["-v", "-c", "fish", "a.txt"])
        .assert()
        .code(1)
        .stdout("0\n")
        .stderr("");
}

#[test]
fn l_prints_only_the_names_of_the_files_that_have_a_match() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\ntwo birds\nred fish\n").unwrap();
    fs::write(dir.path().join("b.txt"), "three cats\n").unwrap();
    fs::write(dir.path().join("c.txt"), "blue fish\n").unwrap();
    for flag in ["-l", "--files-with-matches"] {
        minigrep(&dir)
            .args([flag, "fish", "c.txt", "b.txt", "a.txt"])
            .assert()
            .success()
            .stdout("c.txt\na.txt\n")
            .stderr("");
    }
}

#[test]
fn l_prints_the_name_of_a_single_file_too() {
    let dir = dir();
    fs::create_dir(dir.path().join("sub")).unwrap();
    fs::write(dir.path().join("sub/a.txt"), "one fish\nred fish\n").unwrap();
    minigrep(&dir)
        .args(["-l", "fish", "./sub/a.txt"])
        .assert()
        .success()
        .stdout("./sub/a.txt\n")
        .stderr("");
}

#[test]
fn l_names_standard_input_the_way_grep_does() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    minigrep(&dir)
        .args(["-l", "fish"])
        .write_stdin("blue fish\nred fish\n")
        .assert()
        .success()
        .stdout("(standard input)\n")
        .stderr("");
    minigrep(&dir)
        .args(["-l", "fish", "a.txt", "-"])
        .write_stdin("blue fish\n")
        .assert()
        .success()
        .stdout("a.txt\n(standard input)\n")
        .stderr("");
}

#[test]
fn l_prints_nothing_and_exits_1_when_no_file_has_a_match() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    fs::write(dir.path().join("b.txt"), "").unwrap();
    minigrep(&dir)
        .args(["-l", "cat", "a.txt", "b.txt", "-"])
        .write_stdin("two birds\n")
        .assert()
        .code(1)
        .stdout("")
        .stderr("");
}

#[test]
fn l_with_v_names_the_files_that_have_a_line_that_does_not_match() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\ntwo birds\n").unwrap();
    fs::write(dir.path().join("b.txt"), "three cats\n").unwrap();
    fs::write(dir.path().join("c.txt"), "blue fish\n").unwrap();
    minigrep(&dir)
        .args(["-l", "-v", "fish", "a.txt", "b.txt", "c.txt"])
        .assert()
        .success()
        .stdout("a.txt\nb.txt\n")
        .stderr("");
}

// As in grep, `-l` wins over `-c` in either order, and `-n` has no effect.
#[test]
fn l_with_c_or_n_still_prints_only_names() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\nred fish\n").unwrap();
    fs::write(dir.path().join("b.txt"), "three cats\n").unwrap();
    for flags in [&["-l", "-c"][..], &["-c", "-l"], &["-l", "-n"], &["-lcn"]] {
        minigrep(&dir)
            .args(flags)
            .args(["fish", "a.txt", "b.txt"])
            .assert()
            .success()
            .stdout("a.txt\n")
            .stderr("");
    }
}

#[test]
#[cfg(unix)]
fn l_reports_a_file_that_cannot_be_read_and_names_the_others() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    fs::write(dir.path().join("c.txt"), "blue fish\n").unwrap();
    minigrep(&dir)
        .args(["-l", "fish", "a.txt", "missing.txt", "c.txt"])
        .assert()
        .code(2)
        .stdout("a.txt\nc.txt\n")
        .stderr("minigrep: missing.txt: No such file or directory\n");
}

#[test]
fn q_prints_nothing_and_exits_0_when_a_line_matches() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "two birds\none fish\nred fish\n").unwrap();
    fs::write(dir.path().join("b.txt"), "three cats\n").unwrap();
    for flag in ["-q", "--quiet", "--silent"] {
        minigrep(&dir)
            .args([flag, "fish", "a.txt"])
            .assert()
            .code(0)
            .stdout("")
            .stderr("");
    }
    minigrep(&dir)
        .args(["-q", "fish", "b.txt", "a.txt"])
        .assert()
        .code(0)
        .stdout("")
        .stderr("");
}

#[test]
fn q_prints_nothing_and_exits_1_when_no_line_matches() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    fs::write(dir.path().join("b.txt"), "").unwrap();
    minigrep(&dir)
        .args(["-q", "cat", "a.txt", "b.txt", "-"])
        .write_stdin("two birds\n")
        .assert()
        .code(1)
        .stdout("")
        .stderr("");
}

#[test]
fn q_searches_standard_input() {
    let dir = dir();
    for args in [&["-q", "fish"][..], &["-q", "fish", "-"]] {
        minigrep(&dir)
            .args(args)
            .write_stdin("two birds\nblue fish\n")
            .assert()
            .code(0)
            .stdout("")
            .stderr("");
    }
}

#[test]
fn q_with_v_goes_by_the_lines_that_do_not_match() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\ntwo birds\n").unwrap();
    fs::write(dir.path().join("b.txt"), "red fish\n").unwrap();
    minigrep(&dir)
        .args(["-q", "-v", "fish", "a.txt"])
        .assert()
        .code(0)
        .stdout("");
    minigrep(&dir)
        .args(["-q", "-v", "fish", "b.txt"])
        .assert()
        .code(1)
        .stdout("");
}

// As in grep, `-q` wins over `-l` and `-c` in any order.
#[test]
fn q_with_c_l_or_n_still_prints_nothing() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    fs::write(dir.path().join("b.txt"), "three cats\n").unwrap();
    for flags in [&["-q", "-c"][..], &["-c", "-q"], &["-l", "-q"], &["-qn"], &["-clnq"]] {
        minigrep(&dir)
            .args(flags)
            .args(["fish", "a.txt", "b.txt"])
            .assert()
            .code(0)
            .stdout("")
            .stderr("");
        minigrep(&dir)
            .args(flags)
            .args(["dog", "a.txt", "b.txt"])
            .assert()
            .code(1)
            .stdout("")
            .stderr("");
    }
}

// What grep does: a match makes the exit code 0 even though a file before it
// could not be read. That file is still reported.
#[test]
#[cfg(unix)]
fn q_exits_0_when_a_file_matches_after_one_that_cannot_be_read() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    fs::create_dir(dir.path().join("folder")).unwrap();
    minigrep(&dir)
        .args(["-q", "fish", "missing.txt", "folder", "a.txt"])
        .assert()
        .code(0)
        .stdout("")
        .stderr(
            "minigrep: missing.txt: No such file or directory\n\
             minigrep: folder: Is a directory\n",
        );
}

#[test]
fn q_does_not_open_the_files_after_the_first_match() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    minigrep(&dir)
        .args(["-q", "fish", "a.txt", "missing.txt"])
        .assert()
        .code(0)
        .stdout("")
        .stderr("");
}

#[test]
#[cfg(unix)]
fn q_exits_2_when_a_file_cannot_be_read_and_nothing_matches() {
    let dir = dir();
    fs::write(dir.path().join("b.txt"), "three cats\n").unwrap();
    for files in [["missing.txt", "b.txt"], ["b.txt", "missing.txt"]] {
        minigrep(&dir)
            .args(["-q", "fish"])
            .args(files)
            .assert()
            .code(2)
            .stdout("")
            .stderr("minigrep: missing.txt: No such file or directory\n");
    }
}

// Standard input stays open after the matching line, so the run can only end
// if nothing more is read.
#[test]
fn q_stops_reading_at_the_first_match() {
    use std::io::Write;
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    let dir = dir();
    let mut child = minigrep_std(&dir)
        .args(["-q", "fish"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(b"two birds\none fish\n").unwrap();
    stdin.flush().unwrap();

    let deadline = Instant::now() + Duration::from_secs(30);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() > deadline {
            child.kill().unwrap();
            panic!("still reading standard input after the matching line");
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    drop(stdin);
    assert_eq!(status.code(), Some(0));
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.stdout, b"");
    assert_eq!(output.stderr, b"");
}
