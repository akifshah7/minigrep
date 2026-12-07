//! Context lines: `-A`, `-B` and `-C`, and the `--` between groups.

use std::fs;

use crate::util::{dir, minigrep};

/// Twelve lines, with `fish` on the third, the eighth and the ninth.
const POND: &str = "reeds\nmud\none fish\nfrog\nnewt\nheron\nlily\n\
                    two fish\nred fish\nduck\nswan\nstones\n";

/// A folder with `pond.txt` in it. Gives the folder, which is removed when
/// it is dropped.
fn pond() -> tempfile::TempDir {
    let dir = dir();
    fs::write(dir.path().join("pond.txt"), POND).unwrap();
    dir
}

#[test]
fn after_context_prints_the_lines_after_each_match() {
    let dir = pond();
    for flags in [&["-A", "2"][..], &["-A2"], &["--after-context=2"]] {
        minigrep(&dir)
            .args(flags)
            .args(["fish", "pond.txt"])
            .assert()
            .success()
            .stdout("one fish\nfrog\nnewt\n--\ntwo fish\nred fish\nduck\nswan\n")
            .stderr("");
    }
}

#[test]
fn before_context_prints_the_lines_before_each_match() {
    let dir = pond();
    for flags in [&["-B", "2"][..], &["-B2"], &["--before-context=2"]] {
        minigrep(&dir)
            .args(flags)
            .args(["fish", "pond.txt"])
            .assert()
            .success()
            .stdout("reeds\nmud\none fish\n--\nheron\nlily\ntwo fish\nred fish\n")
            .stderr("");
    }
}

#[test]
fn context_prints_the_lines_before_and_after_each_match() {
    let dir = pond();
    for flags in [&["-C", "1"][..], &["-C1"], &["--context=1"]] {
        minigrep(&dir)
            .args(flags)
            .args(["fish", "pond.txt"])
            .assert()
            .success()
            .stdout("mud\none fish\nfrog\n--\nlily\ntwo fish\nred fish\nduck\n")
            .stderr("");
    }
}

// As in grep, `-NUM` is short for `-C NUM`.
#[test]
fn a_number_as_an_option_is_context_before_and_after() {
    let dir = pond();
    for flags in [&["-1"][..], &["-C", "1"]] {
        minigrep(&dir)
            .args(flags)
            .args(["fish", "pond.txt"])
            .assert()
            .success()
            .stdout("mud\none fish\nfrog\n--\nlily\ntwo fish\nred fish\nduck\n")
            .stderr("");
    }
    // Among other short options, after the files, and with `-A` winning
    // over it for its side.
    for args in [&["-2n", "^one", "pond.txt"][..], &["-n", "^one", "pond.txt", "-2"]] {
        minigrep(&dir)
            .args(args)
            .assert()
            .success()
            .stdout("1-reeds\n2-mud\n3:one fish\n4-frog\n5-newt\n")
            .stderr("");
    }
    minigrep(&dir)
        .args(["-n", "-A", "0", "-2", "^one", "pond.txt"])
        .assert()
        .success()
        .stdout("1-reeds\n2-mud\n3:one fish\n")
        .stderr("");
}

#[test]
fn a_number_given_as_a_pattern_is_searched_for() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "x\ntake -2 away\ny\n").unwrap();
    for args in [&["-e", "-2", "a.txt"][..], &["--", "-2", "a.txt"]] {
        minigrep(&dir)
            .args(args)
            .assert()
            .success()
            .stdout("take -2 away\n")
            .stderr("");
    }
    // Without either, it is context, and the pattern is the next word.
    minigrep(&dir)
        .args(["-2", "a.txt"])
        .write_stdin("a.txt\n")
        .assert()
        .success()
        .stdout("a.txt\n")
        .stderr("");
}

#[test]
fn context_lines_have_a_dash_after_the_line_number() {
    let dir = pond();
    minigrep(&dir)
        .args(["-n", "-C", "1", "fish", "pond.txt"])
        .assert()
        .success()
        .stdout("2-mud\n3:one fish\n4-frog\n--\n7-lily\n8:two fish\n9:red fish\n10-duck\n")
        .stderr("");
}

#[test]
fn context_lines_have_a_dash_after_the_file_name() {
    let dir = pond();
    fs::write(dir.path().join("b.txt"), "cat\nblue fish\n").unwrap();
    minigrep(&dir)
        .args(["-B", "1", "^one|blue", "pond.txt", "b.txt"])
        .assert()
        .success()
        .stdout("pond.txt-mud\npond.txt:one fish\n--\nb.txt-cat\nb.txt:blue fish\n")
        .stderr("");
    minigrep(&dir)
        .args(["-n", "-B", "1", "^one|blue", "pond.txt", "b.txt"])
        .assert()
        .success()
        .stdout("pond.txt-2-mud\npond.txt:3:one fish\n--\nb.txt-1-cat\nb.txt:2:blue fish\n")
        .stderr("");
}

#[test]
fn groups_that_touch_or_overlap_are_printed_as_one_with_each_line_once() {
    let dir = pond();
    // `newt` and `heron` are the two lines after one match and the two
    // before the next.
    minigrep(&dir)
        .args(["-n", "-C", "2", "fish", "pond.txt"])
        .assert()
        .success()
        .stdout(
            "1-reeds\n2-mud\n3:one fish\n4-frog\n5-newt\n6-heron\n7-lily\n8:two fish\n\
             9:red fish\n10-duck\n11-swan\n",
        )
        .stderr("");
    minigrep(&dir)
        .args(["-n", "-C", "3", "fish", "pond.txt"])
        .assert()
        .success()
        .stdout(
            "1-reeds\n2-mud\n3:one fish\n4-frog\n5-newt\n6-heron\n7-lily\n8:two fish\n\
             9:red fish\n10-duck\n11-swan\n12-stones\n",
        )
        .stderr("");
}

#[test]
fn separator_comes_between_groups_and_not_before_the_first_or_after_the_last() {
    let dir = dir();
    fs::write(
        dir.path().join("a.txt"),
        "fish 1\nb\nc\nfish 4\ne\nf\ng\nfish 8\n",
    )
    .unwrap();
    minigrep(&dir)
        .args(["-A", "1", "fish", "a.txt"])
        .assert()
        .success()
        .stdout("fish 1\nb\n--\nfish 4\ne\n--\nfish 8\n")
        .stderr("");
}

#[test]
fn separator_comes_between_the_groups_of_two_files() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\nfrog\n").unwrap();
    fs::write(dir.path().join("b.txt"), "newt\n").unwrap();
    fs::write(dir.path().join("c.txt"), "red fish\nduck\n").unwrap();
    minigrep(&dir)
        .args(["-A", "1", "fish", "a.txt", "b.txt", "c.txt", "-"])
        .write_stdin("blue fish")
        .assert()
        .success()
        .stdout(
            "a.txt:one fish\na.txt-frog\n--\nc.txt:red fish\nc.txt-duck\n--\n\
             (standard input):blue fish\n",
        )
        .stderr("");
}

#[test]
fn no_separator_without_a_context_flag() {
    let dir = pond();
    minigrep(&dir)
        .args(["fish", "pond.txt", "pond.txt"])
        .assert()
        .success()
        .stdout(
            "pond.txt:one fish\npond.txt:two fish\npond.txt:red fish\n\
             pond.txt:one fish\npond.txt:two fish\npond.txt:red fish\n",
        )
        .stderr("");
}

#[test]
fn context_of_no_lines_prints_the_matches_with_separators_as_in_grep() {
    let dir = pond();
    for flags in [["-A", "0"], ["-B", "0"], ["-C", "0"]] {
        minigrep(&dir)
            .args(flags)
            .args(["fish", "pond.txt"])
            .assert()
            .success()
            .stdout("one fish\n--\ntwo fish\nred fish\n")
            .stderr("");
    }
}

#[test]
fn after_and_before_context_win_over_context_in_any_order() {
    let dir = pond();
    let cases: [&[&str]; 2] = [&["-C", "2", "-A", "0"], &["-A", "0", "-C", "2"]];
    for flags in cases {
        minigrep(&dir)
            .args(flags)
            .args(["-n", "^one", "pond.txt"])
            .assert()
            .success()
            .stdout("1-reeds\n2-mud\n3:one fish\n")
            .stderr("");
    }
    let cases: [&[&str]; 2] = [&["-C", "2", "-B", "1"], &["-B", "1", "-C", "2"]];
    for flags in cases {
        minigrep(&dir)
            .args(flags)
            .args(["-n", "^one", "pond.txt"])
            .assert()
            .success()
            .stdout("2-mud\n3:one fish\n4-frog\n5-newt\n")
            .stderr("");
    }
}

#[test]
fn context_stops_at_the_start_and_the_end_of_the_file() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\nfrog\nred fish").unwrap();
    minigrep(&dir)
        .args(["-n", "-C", "5", "fish", "a.txt"])
        .assert()
        .success()
        .stdout("1:one fish\n2-frog\n3:red fish\n")
        .stderr("");
    // A number too big to hold stands for every line, as in grep.
    minigrep(&dir)
        .args(["-n", "-C", "99999999999999999999999999", "frog", "a.txt"])
        .assert()
        .success()
        .stdout("1-one fish\n2:frog\n3-red fish\n")
        .stderr("");
}

#[test]
fn context_lines_come_out_exactly_as_they_went_in() {
    let dir = dir();
    fs::write(
        dir.path().join("a.txt"),
        b"caf\xe9\r\none fish\r\n\xff\xfe\nlast",
    )
    .unwrap();
    let output = minigrep(&dir)
        .args(["-n", "-C", "2", "fish", "a.txt"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        output.stdout,
        b"1-caf\xe9\r\n2:one fish\r\n3-\xff\xfe\n4-last\n"
    );
    assert_eq!(output.stderr, b"");
}

#[test]
fn context_with_v_is_the_lines_that_match() {
    let dir = pond();
    minigrep(&dir)
        .args(["-v", "-n", "-C", "1", "a|e|o|u", "pond.txt"])
        .assert()
        .success()
        .stdout("6-heron\n7:lily\n8-two fish\n")
        .stderr("");
}

#[test]
fn context_changes_nothing_with_c_l_or_q() {
    let dir = pond();
    minigrep(&dir)
        .args(["-c", "-C", "2", "fish", "pond.txt", "pond.txt"])
        .assert()
        .success()
        .stdout("pond.txt:3\npond.txt:3\n")
        .stderr("");
    minigrep(&dir)
        .args(["-l", "-A", "2", "fish", "pond.txt", "pond.txt"])
        .assert()
        .success()
        .stdout("pond.txt\npond.txt\n")
        .stderr("");
    minigrep(&dir)
        .args(["-q", "-B", "2", "fish", "pond.txt"])
        .assert()
        .success()
        .stdout("")
        .stderr("");
}

#[test]
fn context_prints_nothing_and_exits_1_when_nothing_matched() {
    let dir = pond();
    minigrep(&dir)
        .args(["-C", "2", "shark", "pond.txt"])
        .assert()
        .code(1)
        .stdout("")
        .stderr("");
}

#[test]
fn context_works_on_standard_input() {
    let dir = dir();
    minigrep(&dir)
        .args(["-n", "-C", "1", "fish"])
        .write_stdin(POND)
        .assert()
        .success()
        .stdout("2-mud\n3:one fish\n4-frog\n--\n7-lily\n8:two fish\n9:red fish\n10-duck\n")
        .stderr("");
}

#[test]
fn context_works_under_a_folder() {
    let dir = dir();
    fs::create_dir_all(dir.path().join("tree/sub")).unwrap();
    fs::write(dir.path().join("tree/sub/b.txt"), "cat\nblue fish\ndog\n").unwrap();
    fs::write(dir.path().join("tree/a.txt"), POND).unwrap();
    minigrep(&dir)
        .args(["-r", "-n", "-A", "1", "^one|blue", "tree"])
        .assert()
        .success()
        .stdout(
            "tree/a.txt:3:one fish\ntree/a.txt-4-frog\n--\n\
             tree/sub/b.txt:2:blue fish\ntree/sub/b.txt-3-dog\n",
        )
        .stderr("");
}

#[test]
fn message_about_a_file_comes_between_the_groups_around_it() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\nfrog\n").unwrap();
    fs::write(dir.path().join("c.txt"), "newt\nred fish\n").unwrap();
    minigrep(&dir)
        .args(["-C", "1", "fish", "a.txt", "missing.txt", "c.txt"])
        .assert()
        .code(2)
        .stdout("a.txt:one fish\na.txt-frog\n--\nc.txt-newt\nc.txt:red fish\n")
        .stderr("minigrep: missing.txt: No such file or directory\n");
}

#[test]
fn binary_file_has_no_context_lines() {
    let dir = dir();
    fs::write(dir.path().join("a.bin"), b"frog\none fish\nnewt\n\0\n").unwrap();
    minigrep(&dir)
        .args(["-C", "1", "fish", "a.bin"])
        .assert()
        .code(0)
        .stdout("")
        .stderr("minigrep: a.bin: binary file matches\n");
}

// Past the first chunk, which is the first 8 KiB, a file is text until the
// first line with a NUL. No line from there on is printed as context either.
#[test]
fn context_ends_where_a_file_turns_binary() {
    let dir = dir();
    let mut content = b"filler\n".repeat(2000);
    content.extend_from_slice(b"one fish\nfrog\nNUL \0\nnewt\n");
    fs::write(dir.path().join("late.bin"), content).unwrap();
    minigrep(&dir)
        .args(["-n", "-A", "3", "fish", "late.bin"])
        .assert()
        .code(0)
        .stdout("2001:one fish\n2002-frog\n")
        .stderr("");
    // The lines before a match in the binary part are not printed for it.
    minigrep(&dir)
        .args(["-n", "-B", "3", "newt", "late.bin"])
        .assert()
        .code(0)
        .stdout("")
        .stderr("minigrep: late.bin: binary file matches\n");
}

// As in grep, the lines after the last match that `-m` allows are still
// printed, and as context lines whatever is on them: `red fish` is not
// looked at for a match.
#[test]
fn m_prints_the_lines_after_the_last_match_as_context_also_one_that_matches() {
    let dir = pond();
    minigrep(&dir)
        .args(["-m", "2", "-n", "-A", "2", "fish", "pond.txt"])
        .assert()
        .success()
        .stdout("3:one fish\n4-frog\n5-newt\n--\n8:two fish\n9-red fish\n10-duck\n")
        .stderr("");
    minigrep(&dir)
        .args(["-m", "1", "-n", "-C", "1", "fish", "pond.txt"])
        .assert()
        .success()
        .stdout("2-mud\n3:one fish\n4-frog\n")
        .stderr("");
    // Each file has its own limit and its own lines after it.
    minigrep(&dir)
        .args(["-m", "1", "-A", "1", "fish", "pond.txt", "pond.txt"])
        .assert()
        .success()
        .stdout("pond.txt:one fish\npond.txt-frog\n--\npond.txt:one fish\npond.txt-frog\n")
        .stderr("");
}

#[test]
fn m_with_v_prints_the_lines_after_the_last_line_that_does_not_match() {
    let dir = pond();
    minigrep(&dir)
        .args(["-m", "3", "-v", "-n", "-A", "2", "fish", "pond.txt"])
        .assert()
        .success()
        .stdout("1:reeds\n2:mud\n3-one fish\n4:frog\n5-newt\n6-heron\n")
        .stderr("");
}

// As in grep, `-o` prints the parts that match of each line that would be
// printed, and the `--` stays where it would be. A context line has no such
// part unless `-v` is given.
#[test]
fn o_prints_no_context_line_and_keeps_the_separators() {
    let dir = pond();
    minigrep(&dir)
        .args(["-o", "-n", "-C", "1", "fish", "pond.txt"])
        .assert()
        .success()
        .stdout("3:fish\n--\n8:fish\n9:fish\n")
        .stderr("");
    // Every line from the first to the eleventh is in one group.
    minigrep(&dir)
        .args(["-o", "-n", "-C", "2", "fish", "pond.txt"])
        .assert()
        .success()
        .stdout("3:fish\n8:fish\n9:fish\n")
        .stderr("");
    minigrep(&dir)
        .args(["-o", "-n", "fish", "pond.txt"])
        .assert()
        .success()
        .stdout("3:fish\n8:fish\n9:fish\n")
        .stderr("");
}

#[test]
fn o_with_v_prints_the_parts_that_match_of_the_context_lines() {
    let dir = pond();
    // The selected lines are the ones without `fish`. `one fish`, `two fish`
    // and `red fish` are next to one, so they are context lines.
    minigrep(&dir)
        .args(["-o", "-v", "-n", "-C", "1", "[a-z]+ fish", "pond.txt"])
        .assert()
        .success()
        .stdout("3-one fish\n8-two fish\n9-red fish\n")
        .stderr("");
    // With no context to print, the separators are all that is left.
    minigrep(&dir)
        .args(["-o", "-v", "-A", "0", "fish", "pond.txt"])
        .assert()
        .success()
        .stdout("--\n--\n")
        .stderr("");
}

#[test]
fn context_that_is_not_a_number_of_lines_is_wrong_usage() {
    let dir = pond();
    // (flags, the flag and value as the message has them)
    let cases: [(&[&str], &str); 8] = [
        (&["-A", "x"], "'x' for '--after-context <NUM>'"),
        (&["-B", "-1"], "'-1' for '--before-context <NUM>'"),
        (&["-C", "1.5"], "'1.5' for '--context <NUM>'"),
        (&["--context="], "'' for '--context <NUM>'"),
        // As in grep, a `=` right after a short option is part of the value.
        (&["-A=1"], "'=1' for '--after-context <NUM>'"),
        (&["-B=1"], "'=1' for '--before-context <NUM>'"),
        (&["-C=1"], "'=1' for '--context <NUM>'"),
        (&["-nC=1"], "'=1' for '--context <NUM>'"),
    ];
    for (flags, named) in cases {
        minigrep(&dir)
            .args(flags)
            .args(["fish", "pond.txt"])
            .assert()
            .code(2)
            .stdout("")
            .stderr(format!(
                "minigrep: invalid value {named}: not a number of lines; \
                 try 'minigrep --help'\n"
            ));
    }
}
