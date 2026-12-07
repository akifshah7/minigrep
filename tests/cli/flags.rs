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
fn w_matches_whole_words_only() {
    let dir = dir();
    let content = "one fish\ncatfish\nfishing\nfish_tank\nfish2\n\
                   red fish, blue fish\n(fish)\nFish\n";
    fs::write(dir.path().join("a.txt"), content).unwrap();
    for flag in ["-w", "--word-regexp"] {
        minigrep(&dir)
            .args([flag, "fish", "a.txt"])
            .assert()
            .success()
            .stdout("one fish\nred fish, blue fish\n(fish)\n")
            .stderr("");
    }
    // Without the flag the word can be part of a longer one.
    minigrep(&dir)
        .args(["-c", "fish", "a.txt"])
        .assert()
        .success()
        .stdout("7\n");
}

// As in grep, the match has to have no word character on either side of
// it. The pattern can be more than a word, and can start or end with
// something that is not a word character.
#[test]
fn w_goes_by_what_is_on_either_side_of_the_match() {
    let dir = dir();
    let content = "at @home\nme@home\nfoo bar\nfoo  bar\nfoobar baz\nxfoobar baz\n\
                   caf\u{e9}\ncaf\u{e9}s\n";
    fs::write(dir.path().join("a.txt"), content).unwrap();
    let cases = [
        ("@home", "at @home\n"),
        ("foo ", "foo  bar\n"),
        ("foo.*", "foo bar\nfoo  bar\nfoobar baz\n"),
        ("fo+|bar", "foo bar\nfoo  bar\n"),
        ("caf", ""),
        ("caf.", "caf\u{e9}\n"),
        ("^foo", "foo bar\nfoo  bar\n"),
        ("baz$", "foobar baz\nxfoobar baz\n"),
    ];
    for (pattern, expected) in cases {
        let code = if expected.is_empty() { 1 } else { 0 };
        minigrep(&dir)
            .args(["-w", pattern, "a.txt"])
            .assert()
            .code(code)
            .stdout(expected)
            .stderr("");
    }
}

#[test]
fn w_exits_1_when_the_pattern_only_matches_inside_longer_words() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "catfish\nfishing\nfish_tank\n").unwrap();
    let cases: &[(&[&str], &str)] = &[(&["-w"], ""), (&["-w", "-c"], "0\n"), (&["-w", "-o"], "")];
    for &(flags, expected) in cases {
        minigrep(&dir)
            .args(flags)
            .args(["fish", "a.txt"])
            .assert()
            .code(1)
            .stdout(expected)
            .stderr("");
    }
}

#[test]
fn w_works_with_each_of_the_other_flags() {
    let dir = dir();
    let content = "one fish\ncatfish\nred fish, blue fish\nFISH\na.b fish\n";
    fs::write(dir.path().join("a.txt"), content).unwrap();
    fs::write(dir.path().join("b.txt"), "fishing\n").unwrap();
    let cases: &[(&[&str], &str)] = &[
        (&["-w", "-i", "fish"], "one fish\nred fish, blue fish\nFISH\na.b fish\n"),
        (&["-w", "-v", "fish"], "catfish\nFISH\n"),
        (&["-w", "-n", "fish"], "1:one fish\n3:red fish, blue fish\n5:a.b fish\n"),
        (&["-w", "-c", "fish"], "3\n"),
        (&["-w", "-l", "fish"], "a.txt\n"),
        (&["-w", "-q", "fish"], ""),
        (&["-w", "-o", "fish"], "fish\nfish\nfish\nfish\n"),
        (&["-w", "-o", "[a-z]+fish|fish"], "fish\ncatfish\nfish\nfish\nfish\n"),
        (&["-w", "-m", "1", "fish"], "one fish\n"),
        (&["-w", "-A", "1", "blue fish"], "red fish, blue fish\nFISH\n"),
        (&["-w", "-F", "a.b"], "a.b fish\n"),
        (&["-w", "-F", "a."], ""),
        (&["-w", "-e", "cat", "-e", "blue"], "red fish, blue fish\n"),
        (&["-w", "one\nFISH"], "one fish\nFISH\n"),
        (&["-wivn", "fish"], "2:catfish\n"),
    ];
    for &(arguments, expected) in cases {
        let code = if expected.is_empty() && !arguments.contains(&"-q") { 1 } else { 0 };
        minigrep(&dir)
            .args(arguments)
            .arg("a.txt")
            .assert()
            .code(code)
            .stdout(expected.to_string())
            .stderr("");
    }
    // With several files, each line has its file name.
    minigrep(&dir)
        .args(["-w", "-c", "fish", "a.txt", "b.txt"])
        .assert()
        .success()
        .stdout("a.txt:3\nb.txt:0\n")
        .stderr("");
}

// The pattern is put between two things of minigrep's own, and what is
// wrong with it is still said of the pattern as it was typed.
#[test]
fn w_names_an_invalid_pattern_as_without_it() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "fish\n").unwrap();
    let plain = minigrep(&dir).args(["fi(sh", "a.txt"]).output().unwrap();
    let whole = minigrep(&dir).args(["-w", "fi(sh", "a.txt"]).output().unwrap();
    assert_eq!(whole.status.code(), Some(2));
    assert_eq!(whole.stdout, b"");
    assert_eq!(whole.stderr, plain.stderr);
    assert!(String::from_utf8(whole.stderr).unwrap().contains("fi(sh"));
}

// Many times what is read at once, so that most lines are passed over in
// blocks. One line in a hundred has the word, and as many have it inside
// a longer one. Some lines have a character outside ASCII, which is where
// a block ends when word characters are asked about.
#[test]
fn w_finds_the_whole_words_of_a_large_file() {
    let dir = dir();
    let mut content = String::new();
    let mut expected = String::new();
    for number in 0..40_000 {
        let line = match number % 100 {
            7 => format!("line {number} has a fish in it\n"),
            31 => format!("line {number} has a catfish in it\n"),
            53 => format!("line {number} is d\u{e9}j\u{e0} vu\n"),
            77 => format!("line {number} has caf\u{e9} fish\n"),
            90 => format!("line {number} has fish\u{e9}\n"),
            _ => format!("line {number} of plain filler text\n"),
        };
        if matches!(number % 100, 7 | 77) {
            expected.push_str(&line);
        }
        content.push_str(&line);
    }
    fs::write(dir.path().join("big.txt"), &content).unwrap();
    minigrep(&dir)
        .args(["-w", "fish", "big.txt"])
        .assert()
        .success()
        .stdout(expected)
        .stderr("");
    minigrep(&dir)
        .args(["-w", "-c", "-v", "fish", "big.txt"])
        .assert()
        .success()
        .stdout("39200\n")
        .stderr("");
    // Under a folder, where the file is searched on another thread.
    minigrep(&dir)
        .args(["-r", "-w", "-c", "fish"])
        .assert()
        .success()
        .stdout("big.txt:800\n")
        .stderr("");
}

#[test]
fn x_matches_whole_lines_only() {
    let dir = dir();
    let content = "fish\none fish\nfish \n fish\nfishing\nFish\n\nfish\n";
    fs::write(dir.path().join("a.txt"), content).unwrap();
    for flag in ["-x", "--line-regexp"] {
        minigrep(&dir)
            .args([flag, "-n", "fish", "a.txt"])
            .assert()
            .success()
            .stdout("1:fish\n8:fish\n")
            .stderr("");
    }
    // Without the flag the pattern can match a part of the line.
    minigrep(&dir)
        .args(["-c", "fish", "a.txt"])
        .assert()
        .success()
        .stdout("6\n");
}

// As in grep, the pattern is taken as a whole: every branch of it has to
// match the line from its first character to its last.
#[test]
fn x_holds_the_whole_pattern_to_the_whole_line() {
    let dir = dir();
    let content = "red\nred fish\nfish\nredfish\nab\n\n  \nfish\r\n";
    fs::write(dir.path().join("a.txt"), content).unwrap();
    let cases = [
        ("red|fish", "red\nfish\n"),
        ("red.*", "red\nred fish\nredfish\n"),
        ("a|ab", "ab\n"),
        ("", "\n"),
        (" *", "\n  \n"),
        ("fish.", "fish\r\n"),
        ("^red$", "red\n"),
        ("re", ""),
    ];
    for (pattern, expected) in cases {
        let code = if expected.is_empty() { 1 } else { 0 };
        minigrep(&dir)
            .args(["-x", pattern, "a.txt"])
            .assert()
            .code(code)
            .stdout(expected)
            .stderr("");
    }
}

#[test]
fn x_exits_1_when_the_pattern_matches_only_a_part_of_each_line() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\nfishing\nfish \n").unwrap();
    let cases: &[(&[&str], &str)] = &[(&["-x"], ""), (&["-x", "-c"], "0\n"), (&["-x", "-o"], "")];
    for &(flags, expected) in cases {
        minigrep(&dir)
            .args(flags)
            .args(["fish", "a.txt"])
            .assert()
            .code(1)
            .stdout(expected)
            .stderr("");
    }
}

#[test]
fn x_works_with_each_of_the_other_flags() {
    let dir = dir();
    let content = "fish\none fish\nFISH\na.b\naxb\nfish\n";
    fs::write(dir.path().join("a.txt"), content).unwrap();
    fs::write(dir.path().join("b.txt"), "fishing\n").unwrap();
    let cases: &[(&[&str], &str)] = &[
        (&["-x", "-i", "fish"], "fish\nFISH\nfish\n"),
        (&["-x", "-v", "fish"], "one fish\nFISH\na.b\naxb\n"),
        (&["-x", "-n", "fish"], "1:fish\n6:fish\n"),
        (&["-x", "-c", "fish"], "2\n"),
        (&["-x", "-l", "fish"], "a.txt\n"),
        (&["-x", "-q", "fish"], ""),
        (&["-x", "-o", "fish"], "fish\nfish\n"),
        (&["-x", "-o", ".*fish"], "fish\none fish\nfish\n"),
        (&["-x", "-m", "1", "fish"], "fish\n"),
        (&["-x", "-A", "1", "FISH"], "FISH\na.b\n"),
        (&["-x", "a.b"], "a.b\naxb\n"),
        (&["-x", "-F", "a.b"], "a.b\n"),
        (&["-x", "-F", "a."], ""),
        (&["-x", "-e", "axb", "-e", "FISH"], "FISH\naxb\n"),
        (&["-x", "one\nFISH"], "FISH\n"),
        (&["-xivn", "fish"], "2:one fish\n4:a.b\n5:axb\n"),
        // `-w` adds nothing to it, in either order.
        (&["-x", "-w", "one fish"], "one fish\n"),
        (&["-w", "-x", "fish"], "fish\nfish\n"),
        (&["-wx", "one"], ""),
    ];
    for &(arguments, expected) in cases {
        let code = if expected.is_empty() && !arguments.contains(&"-q") { 1 } else { 0 };
        minigrep(&dir)
            .args(arguments)
            .arg("a.txt")
            .assert()
            .code(code)
            .stdout(expected.to_string())
            .stderr("");
    }
    // With several files, each line has its file name.
    minigrep(&dir)
        .args(["-x", "-c", "fish", "a.txt", "b.txt"])
        .assert()
        .success()
        .stdout("a.txt:2\nb.txt:0\n")
        .stderr("");
}

#[test]
fn x_names_an_invalid_pattern_as_without_it() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "fish\n").unwrap();
    let plain = minigrep(&dir).args(["fi(sh", "a.txt"]).output().unwrap();
    let whole = minigrep(&dir).args(["-x", "fi(sh", "a.txt"]).output().unwrap();
    assert_eq!(whole.status.code(), Some(2));
    assert_eq!(whole.stdout, b"");
    assert_eq!(whole.stderr, plain.stderr);
    assert!(String::from_utf8(whole.stderr).unwrap().contains("fi(sh"));
}

// Many times what is read at once, so that most lines are passed over in
// blocks. One line in a hundred is the pattern and nothing else, and as
// many have it with more around it.
#[test]
fn x_finds_the_whole_lines_of_a_large_file() {
    let dir = dir();
    let mut content = String::new();
    let mut numbers = String::new();
    for number in 0..40_000 {
        match number % 100 {
            7 => {
                content.push_str("a fish\n");
                numbers.push_str(&format!("{}:a fish\n", number + 1));
            }
            31 => content.push_str("a fish \n"),
            53 => content.push_str("not a fish\n"),
            77 => content.push_str("a fish\r\n"),
            _ => content.push_str(&format!("line {number} of plain filler text\n")),
        }
    }
    fs::write(dir.path().join("big.txt"), &content).unwrap();
    minigrep(&dir)
        .args(["-x", "-n", "a fish", "big.txt"])
        .assert()
        .success()
        .stdout(numbers)
        .stderr("");
    minigrep(&dir)
        .args(["-x", "-c", "-F", "a fish", "big.txt"])
        .assert()
        .success()
        .stdout("400\n")
        .stderr("");
    minigrep(&dir)
        .args(["-x", "-c", "-v", "a fish", "big.txt"])
        .assert()
        .success()
        .stdout("39600\n")
        .stderr("");
    // Under a folder, where the file is searched on another thread.
    minigrep(&dir)
        .args(["-r", "-x", "-c", "a fish.?"])
        .assert()
        .success()
        .stdout("big.txt:1200\n")
        .stderr("");
}

#[test]
fn fixed_strings_takes_the_pattern_as_plain_text() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "a.b\naxb\nfoo(bar)\nfoo\n2 * 3\n").unwrap();
    let cases = [("a.b", "a.b\n"), ("foo(", "foo(bar)\n"), ("*", "2 * 3\n")];
    for flag in ["-F", "--fixed-strings"] {
        for (pattern, expected) in cases {
            minigrep(&dir)
                .args([flag, pattern, "a.txt"])
                .assert()
                .success()
                .stdout(expected)
                .stderr("");
        }
    }
    // Without the flag the dot is a wildcard, and the other two are not
    // valid patterns.
    minigrep(&dir)
        .args(["a.b", "a.txt"])
        .assert()
        .success()
        .stdout("a.b\naxb\n");
    for pattern in ["foo(", "*"] {
        minigrep(&dir).args([pattern, "a.txt"]).assert().code(2);
    }
}

#[test]
fn fixed_strings_exits_1_when_the_text_is_on_no_line() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "axb\nfoo\n").unwrap();
    for pattern in ["a.b", "foo(", "*", "^", "$"] {
        minigrep(&dir)
            .args(["-F", pattern, "a.txt"])
            .assert()
            .code(1)
            .stdout("")
            .stderr("");
    }
}

#[test]
fn fixed_strings_works_with_each_of_the_other_flags() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "a.b\naxb\nA.B\n").unwrap();
    fs::write(dir.path().join("b.txt"), "axb\n").unwrap();
    let cases: &[(&[&str], &str)] = &[
        (&["-F", "-i"], "a.b\nA.B\n"),
        (&["-F", "-v"], "axb\nA.B\n"),
        (&["-F", "-n"], "1:a.b\n"),
        (&["-F", "-c"], "1\n"),
        (&["-F", "-l"], "a.txt\n"),
        (&["-F", "-q"], ""),
        (&["-Fivn"], "2:axb\n"),
        (&["-c", "-i", "-F"], "2\n"),
    ];
    for &(flags, expected) in cases {
        minigrep(&dir)
            .args(flags)
            .args(["a.b", "a.txt"])
            .assert()
            .success()
            .stdout(expected.to_string())
            .stderr("");
    }
    // Where the text is on no line, each mode says so in its own way.
    let cases: &[(&[&str], i32, &str)] = &[
        (&["-F", "-i"], 1, ""),
        (&["-F", "-v"], 0, "axb\n"),
        (&["-F", "-c"], 1, "0\n"),
        (&["-F", "-l"], 1, ""),
        (&["-F", "-q"], 1, ""),
    ];
    for &(flags, code, expected) in cases {
        minigrep(&dir)
            .args(flags)
            .args(["a.b", "b.txt"])
            .assert()
            .code(code)
            .stdout(expected.to_string())
            .stderr("");
    }
}

#[test]
fn fixed_strings_searches_several_files_and_standard_input() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "a.b\naxb\n").unwrap();
    fs::write(dir.path().join("b.txt"), "axb\n").unwrap();
    minigrep(&dir)
        .args(["-F", "-n", "a.b", "b.txt", "-", "a.txt"])
        .write_stdin("axb\nxa.by\n")
        .assert()
        .success()
        .stdout("(standard input):2:xa.by\na.txt:1:a.b\n")
        .stderr("");
}

#[test]
fn fixed_strings_with_newlines_is_several_plain_texts() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "a.b\naxb\nfoo(bar)\n2 * 3\n").unwrap();
    minigrep(&dir)
        .args(["-F", "foo(\n*\nx.b", "a.txt"])
        .assert()
        .success()
        .stdout("foo(bar)\n2 * 3\n")
        .stderr("");
}

#[test]
fn several_patterns_work_with_each_of_the_other_flags() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\ntwo birds\nRed Fish\nblue cat\n").unwrap();
    let cases: &[(&[&str], &str)] = &[
        (&["-i"], "one fish\nRed Fish\nblue cat\n"),
        (&["-v"], "two birds\nRed Fish\n"),
        (&["-n"], "1:one fish\n4:blue cat\n"),
        (&["-c"], "2\n"),
        (&["-l"], "a.txt\n"),
        (&["-q"], ""),
        (&["-F"], "one fish\nblue cat\n"),
        (&["-Fivn"], "2:two birds\n"),
    ];
    for &(flags, expected) in cases {
        minigrep(&dir)
            .args(flags)
            .args(["fish\ncat", "a.txt"])
            .assert()
            .success()
            .stdout(expected.to_string())
            .stderr("");
    }
    minigrep(&dir)
        .args(["dog\nhorse", "a.txt"])
        .assert()
        .code(1)
        .stdout("")
        .stderr("");
}

#[test]
fn e_can_be_given_several_times_and_a_line_matching_any_pattern_is_selected() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\ntwo birds\nred fish\nblue cat\n").unwrap();
    minigrep(&dir)
        .args(["-e", "bird", "-e", "cat", "a.txt"])
        .assert()
        .success()
        .stdout("two birds\nblue cat\n")
        .stderr("");
    for args in [&["-e", "bird"][..], &["-ebird"], &["--regexp", "bird"], &["--regexp=bird"]] {
        minigrep(&dir)
            .args(args)
            .arg("a.txt")
            .assert()
            .success()
            .stdout("two birds\n")
            .stderr("");
    }
    minigrep(&dir)
        .args(["-e", "dog", "-e", "horse", "a.txt"])
        .assert()
        .code(1)
        .stdout("")
        .stderr("");
}

#[test]
fn e_takes_a_pattern_that_starts_with_a_dash() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "-x marks\nno dash\nvalue --count here\n").unwrap();
    minigrep(&dir)
        .args(["-e", "-x", "a.txt"])
        .assert()
        .success()
        .stdout("-x marks\n")
        .stderr("");
    minigrep(&dir)
        .args(["-e", "--count", "-e", "-x", "a.txt"])
        .assert()
        .success()
        .stdout("-x marks\nvalue --count here\n")
        .stderr("");
}

#[test]
fn e_takes_an_equals_sign_right_after_it_as_the_start_of_the_pattern() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "a=fish\nfish\na = b\n").unwrap();
    for args in [&["-e=fish"][..], &["-e", "=fish"], &["--regexp==fish"]] {
        minigrep(&dir)
            .args(args)
            .arg("a.txt")
            .assert()
            .success()
            .stdout("a=fish\n")
            .stderr("");
    }
    minigrep(&dir)
        .args(["-ne=", "a.txt"])
        .assert()
        .success()
        .stdout("1:a=fish\n3:a = b\n")
        .stderr("");
    minigrep(&dir)
        .args(["--regexp=fish", "a.txt"])
        .assert()
        .success()
        .stdout("a=fish\nfish\n")
        .stderr("");
}

#[test]
fn e_makes_every_argument_that_is_not_an_option_a_file() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    fs::write(dir.path().join("b.txt"), "red fish\ntwo birds\n").unwrap();
    minigrep(&dir)
        .args(["-e", "fish", "a.txt", "b.txt"])
        .assert()
        .success()
        .stdout("a.txt:one fish\nb.txt:red fish\n")
        .stderr("");
    // Also one that comes before the `-e`.
    minigrep(&dir)
        .args(["a.txt", "-e", "fish", "-e", "bird", "b.txt"])
        .assert()
        .success()
        .stdout("a.txt:one fish\nb.txt:red fish\nb.txt:two birds\n")
        .stderr("");
}

#[test]
fn e_searches_standard_input_when_no_file_is_given() {
    let dir = dir();
    minigrep(&dir)
        .args(["-e", "fish", "-e", "cat"])
        .write_stdin("one fish\ntwo birds\nblue cat\n")
        .assert()
        .success()
        .stdout("one fish\nblue cat\n")
        .stderr("");
}

#[test]
fn e_works_with_each_of_the_other_flags() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\ntwo birds\nRed Fish\nblue c.t\n").unwrap();
    let cases: &[(&[&str], &str)] = &[
        (&["-i"], "one fish\nRed Fish\nblue c.t\n"),
        (&["-v"], "two birds\nRed Fish\n"),
        (&["-n"], "1:one fish\n4:blue c.t\n"),
        (&["-c"], "2\n"),
        (&["-l"], "a.txt\n"),
        (&["-q"], ""),
        (&["-F"], "one fish\nblue c.t\n"),
        (&["-Fivn"], "2:two birds\n"),
    ];
    for &(flags, expected) in cases {
        minigrep(&dir)
            .args(flags)
            .args(["-e", "fish", "-e", "c.t", "a.txt"])
            .assert()
            .success()
            .stdout(expected.to_string())
            .stderr("");
    }
    // With `-F` each pattern is plain text.
    minigrep(&dir)
        .args(["-F", "-e", "f.sh", "-e", "c.t", "a.txt"])
        .assert()
        .success()
        .stdout("blue c.t\n")
        .stderr("");
}

// Ten patterns, most of which are on no line. That many are looked for all
// at once, and the output is what looking for each of them gives.
#[test]
fn e_given_many_times_works_with_each_of_the_other_flags() {
    let dir = dir();
    let content = "one fish\ntwo birds\nRed Fish\nblue cat\na dogfish\n";
    fs::write(dir.path().join("a.txt"), content).unwrap();
    let patterns = ["zebra", "fish", "yak", "cat", "newt", "dog", "dogf", "emu", "^two", "gnu"];
    let cases: &[(&[&str], &str)] = &[
        (&[], "one fish\ntwo birds\nblue cat\na dogfish\n"),
        (&["-i"], content),
        (&["-v"], "Red Fish\n"),
        (&["-c"], "4\n"),
        (&["-vc"], "1\n"),
        (&["-n", "-A", "1"], "1:one fish\n2:two birds\n3-Red Fish\n4:blue cat\n5:a dogfish\n"),
        // Of `dog` and `dogf`, which start together, the longer one. The
        // `fish` after it starts inside that part.
        (&["-o"], "fish\ntwo\ncat\ndogf\n"),
        (&["-oin"], "1:fish\n2:two\n3:Fish\n4:cat\n5:dogf\n"),
        (
            &["--color=always"],
            "one \x1b[1m\x1b[31mfish\x1b[0m\n\x1b[1m\x1b[31mtwo\x1b[0m birds\n\
             blue \x1b[1m\x1b[31mcat\x1b[0m\na \x1b[1m\x1b[31mdogf\x1b[0mish\n",
        ),
    ];
    for &(flags, expected) in cases {
        let mut command = minigrep(&dir);
        command.args(flags);
        for pattern in patterns {
            command.args(["-e", pattern]);
        }
        command.arg("a.txt").assert().success().stdout(expected.to_string()).stderr("");
        // The same patterns as the lines of one argument.
        minigrep(&dir)
            .args(flags)
            .args([&patterns.join("\n"), "a.txt"])
            .assert()
            .success()
            .stdout(expected.to_string())
            .stderr("");
    }
    // None of them is on a line.
    let mut command = minigrep(&dir);
    for pattern in ["zebra", "yak", "newt", "emu", "gnu", "eel", "ox", "ram", "hen"] {
        command.args(["-e", pattern]);
    }
    command.arg("a.txt").assert().code(1).stdout("").stderr("");
}

#[test]
fn e_with_newlines_in_a_pattern_adds_each_line_as_a_pattern() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\ntwo birds\nred fish\nblue cat\n").unwrap();
    minigrep(&dir)
        .args(["-e", "one\nbird", "-e", "cat", "a.txt"])
        .assert()
        .success()
        .stdout("one fish\ntwo birds\nblue cat\n")
        .stderr("");
}

/// `fish` on lines 2, 5, 6 and 9 of ten.
const FOUR_FISH: &str = "frog\nfish 2\nnewt\nheron\nfish 5\nfish 6\nlily\nduck\nfish 9\nswan\n";

#[test]
fn m_stops_after_that_many_matching_lines() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), FOUR_FISH).unwrap();
    for flags in [&["-m", "2"][..], &["-m2"], &["--max-count=2"]] {
        minigrep(&dir)
            .args(flags)
            .args(["-n", "fish", "a.txt"])
            .assert()
            .success()
            .stdout("2:fish 2\n5:fish 5\n")
            .stderr("");
    }
    // A file with fewer matching lines is printed as without the flag.
    minigrep(&dir)
        .args(["-m", "7", "-n", "fish", "a.txt"])
        .assert()
        .success()
        .stdout("2:fish 2\n5:fish 5\n6:fish 6\n9:fish 9\n")
        .stderr("");
    minigrep(&dir)
        .args(["-m", "2", "shark", "a.txt"])
        .assert()
        .code(1)
        .stdout("")
        .stderr("");
}

#[test]
fn m_counts_for_each_input_on_its_own() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), FOUR_FISH).unwrap();
    fs::write(dir.path().join("b.txt"), "fish 1\ncat\nfish 3\n").unwrap();
    minigrep(&dir)
        .args(["-m", "1", "-n", "fish", "a.txt", "-", "b.txt"])
        .write_stdin("dog\nfish 2\nfish 3\n")
        .assert()
        .success()
        .stdout("a.txt:2:fish 2\n(standard input):2:fish 2\nb.txt:1:fish 1\n")
        .stderr("");
}

#[test]
fn m_counts_for_each_file_under_a_folder() {
    let dir = dir();
    fs::create_dir_all(dir.path().join("tree/sub")).unwrap();
    fs::write(dir.path().join("tree/a.txt"), FOUR_FISH).unwrap();
    fs::write(dir.path().join("tree/sub/b.txt"), "fish 1\ncat\nfish 3\n").unwrap();
    minigrep(&dir)
        .args(["-r", "-m", "1", "-n", "fish", "tree"])
        .assert()
        .success()
        .stdout("tree/a.txt:2:fish 2\ntree/sub/b.txt:1:fish 1\n")
        .stderr("");
}

#[test]
fn m_with_c_prints_no_count_above_the_limit() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), FOUR_FISH).unwrap();
    fs::write(dir.path().join("b.txt"), "fish 1\ncat\n").unwrap();
    minigrep(&dir)
        .args(["-m", "3", "-c", "fish", "a.txt", "b.txt"])
        .assert()
        .success()
        .stdout("a.txt:3\nb.txt:1\n")
        .stderr("");
}

#[test]
fn m_with_v_goes_by_the_lines_that_do_not_match() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), FOUR_FISH).unwrap();
    minigrep(&dir)
        .args(["-m", "3", "-v", "-n", "fish", "a.txt"])
        .assert()
        .success()
        .stdout("1:frog\n3:newt\n4:heron\n")
        .stderr("");
    minigrep(&dir)
        .args(["-m", "3", "-v", "-c", "fish", "a.txt"])
        .assert()
        .success()
        .stdout("3\n")
        .stderr("");
    minigrep(&dir)
        .args(["-m", "9", "-v", "-c", "fish", "a.txt"])
        .assert()
        .success()
        .stdout("6\n")
        .stderr("");
}

#[test]
fn m_with_o_prints_every_part_of_the_lines_it_allows() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish, two fish\nred fish\nblue fish\n").unwrap();
    minigrep(&dir)
        .args(["-m", "2", "-o", "-n", "fish", "a.txt"])
        .assert()
        .success()
        .stdout("1:fish\n1:fish\n2:fish\n")
        .stderr("");
}

#[test]
fn m_changes_nothing_with_l_or_q() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), FOUR_FISH).unwrap();
    fs::write(dir.path().join("b.txt"), "fish 1\n").unwrap();
    minigrep(&dir)
        .args(["-m", "1", "-l", "fish", "a.txt", "b.txt"])
        .assert()
        .success()
        .stdout("a.txt\nb.txt\n")
        .stderr("");
    minigrep(&dir)
        .args(["-m", "3", "-q", "fish", "a.txt"])
        .assert()
        .success()
        .stdout("")
        .stderr("");
}

// As in grep, no line can be selected with `-m 0`, so the run ends before
// any input is opened.
#[test]
fn m_0_exits_1_at_once_without_opening_any_input() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), FOUR_FISH).unwrap();
    let cases: [&[&str]; 6] = [
        &["-m", "0", "fish", "a.txt"],
        &["-m", "0", "-c", "fish", "a.txt", "a.txt"],
        &["-m", "0", "-l", "fish", "a.txt"],
        &["-m", "0", "-v", "fish", "a.txt"],
        &["-m", "0", "fish", "a.txt", "missing.txt", "."],
        &["-m", "0", "-r", "fish"],
    ];
    for args in cases {
        minigrep(&dir)
            .args(args)
            .assert()
            .code(1)
            .stdout("")
            .stderr("");
    }
}

#[test]
fn m_0_still_reports_a_pattern_or_a_glob_that_cannot_be_used() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), FOUR_FISH).unwrap();
    minigrep(&dir)
        .args(["-m", "0", "fi(sh", "a.txt"])
        .assert()
        .code(2)
        .stdout("")
        .stderr("minigrep: invalid pattern 'fi(sh' at character 3: unclosed group\n");
    minigrep(&dir)
        .args(["-m", "0", "-r", "--include", "", "fish"])
        .assert()
        .code(2)
        .stdout("");
}

#[test]
fn m_below_0_or_too_big_to_hold_is_no_limit() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), FOUR_FISH).unwrap();
    for value in ["-1", "-7", "99999999999999999999999999"] {
        minigrep(&dir)
            .args(["-m", value, "-c", "fish", "a.txt"])
            .assert()
            .success()
            .stdout("4\n")
            .stderr("");
        minigrep(&dir)
            .args(["-m", value, "-c", "-v", "fish", "a.txt"])
            .assert()
            .success()
            .stdout("6\n")
            .stderr("");
    }
}

#[test]
fn m_that_is_not_a_number_of_lines_is_wrong_usage() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), FOUR_FISH).unwrap();
    for value in ["x", "1x", "", "1.5"] {
        minigrep(&dir)
            .args(["-m", value, "fish", "a.txt"])
            .assert()
            .code(2)
            .stdout("")
            .stderr(format!(
                "minigrep: invalid value '{value}' for '--max-count <NUM>': \
                 not a number of lines; try 'minigrep --help'\n"
            ));
    }
    // As in grep, a `=` right after `-m` is part of the value.
    minigrep(&dir)
        .args(["-m=1", "fish", "a.txt"])
        .assert()
        .code(2)
        .stdout("")
        .stderr(
            "minigrep: invalid value '=1' for '--max-count <NUM>': \
             not a number of lines; try 'minigrep --help'\n",
        );
    minigrep(&dir)
        .args(["--max-count=1", "fish", "a.txt"])
        .assert()
        .success()
        .stderr("");
}

#[test]
fn m_stops_reading_at_the_last_line_it_allows() {
    use std::io::Write;
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    let dir = dir();
    let mut child = minigrep_std(&dir)
        .args(["-m", "2", "-A", "1", "fish"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The input stays open: only the limit can end the run.
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(b"one fish\ntwo birds\nred fish\nfrog\n").unwrap();
    stdin.flush().unwrap();

    let deadline = Instant::now() + Duration::from_secs(30);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() > deadline {
            child.kill().unwrap();
            panic!("still reading standard input after the last line the limit allows");
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    drop(stdin);
    assert_eq!(status.code(), Some(0));
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.stdout, b"one fish\ntwo birds\nred fish\nfrog\n");
    assert_eq!(output.stderr, b"");
}

#[test]
fn o_prints_only_the_parts_that_match_each_on_a_line_of_its_own() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish, two fish\ntwo birds\nred fish\n").unwrap();
    for flag in ["-o", "--only-matching"] {
        minigrep(&dir)
            .args([flag, "fish", "a.txt"])
            .assert()
            .success()
            .stdout("fish\nfish\nfish\n")
            .stderr("");
    }
    minigrep(&dir)
        .args(["-o", "[a-z]+ fish", "a.txt"])
        .assert()
        .success()
        .stdout("one fish\ntwo fish\nred fish\n")
        .stderr("");
}

#[test]
fn o_puts_the_file_name_and_the_line_number_before_each_part() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish, two fish\ntwo birds\nred fish\n").unwrap();
    fs::write(dir.path().join("b.txt"), "blue fish\n").unwrap();
    minigrep(&dir)
        .args(["-o", "-n", "fish", "a.txt"])
        .assert()
        .success()
        .stdout("1:fish\n1:fish\n3:fish\n")
        .stderr("");
    minigrep(&dir)
        .args(["-o", "[a-z]+ fish", "a.txt", "b.txt"])
        .assert()
        .success()
        .stdout("a.txt:one fish\na.txt:two fish\na.txt:red fish\nb.txt:blue fish\n")
        .stderr("");
    minigrep(&dir)
        .args(["-on", "[a-z]+ fish", "b.txt", "-", "a.txt"])
        .write_stdin("no birds\nbig fish")
        .assert()
        .success()
        .stdout(
            "b.txt:1:blue fish\n(standard input):2:big fish\n\
             a.txt:1:one fish\na.txt:1:two fish\na.txt:3:red fish\n",
        )
        .stderr("");
}

#[test]
fn o_exits_1_and_prints_nothing_when_no_line_matches() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    minigrep(&dir)
        .args(["-o", "cat", "a.txt"])
        .assert()
        .code(1)
        .stdout("")
        .stderr("");
}

#[test]
fn o_works_with_i_and_f_and_prints_the_text_as_the_file_has_it() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "One Fish, two FISH\na.b axb A.B\n").unwrap();
    minigrep(&dir)
        .args(["-o", "-i", "fish", "a.txt"])
        .assert()
        .success()
        .stdout("Fish\nFISH\n")
        .stderr("");
    minigrep(&dir)
        .args(["-o", "-F", "a.b", "a.txt"])
        .assert()
        .success()
        .stdout("a.b\n")
        .stderr("");
    minigrep(&dir)
        .args(["-oFi", "a.b", "a.txt"])
        .assert()
        .success()
        .stdout("a.b\nA.B\n")
        .stderr("");
}

#[test]
fn o_with_several_patterns_prints_the_part_that_starts_first_and_is_longest() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "red fish, blue cat\nfishing\n").unwrap();
    // In either order: where a part is on the line decides, not which
    // pattern found it.
    let cases: [&[&str]; 3] = [
        &["-e", "cat", "-e", "fish", "-e", "fi", "-e", "red fish"],
        &["-e", "red fish", "-e", "fi", "-e", "fish", "-e", "cat"],
        &["cat\nfish\nfi\nred fish"],
    ];
    for patterns in cases {
        minigrep(&dir)
            .args(["-o", "-n"])
            .args(patterns)
            .arg("a.txt")
            .assert()
            .success()
            .stdout("1:red fish\n1:cat\n2:fish\n")
            .stderr("");
    }
}

#[test]
fn o_prints_nothing_for_a_line_that_matches_without_any_text() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\nxx ox\n").unwrap();
    // The empty pattern matches every line, and no text on it.
    minigrep(&dir)
        .args(["-o", "", "a.txt"])
        .assert()
        .success()
        .stdout("")
        .stderr("");
    // `x*` matches the first line without any text, so the line is selected
    // and has nothing to print.
    minigrep(&dir)
        .args(["-o", "-n", "x*", "a.txt"])
        .assert()
        .success()
        .stdout("2:xx\n2:x\n")
        .stderr("");
}

#[test]
fn o_with_v_prints_nothing_and_exits_by_the_lines_that_do_not_match() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\ntwo birds\nred fish\n").unwrap();
    fs::write(dir.path().join("b.txt"), "one fish\nred fish\n").unwrap();
    // A selected line is one that does not match, so no part of it does.
    minigrep(&dir)
        .args(["-o", "-v", "-n", "fish", "a.txt"])
        .assert()
        .success()
        .stdout("")
        .stderr("");
    minigrep(&dir)
        .args(["-o", "-v", "fish", "b.txt"])
        .assert()
        .code(1)
        .stdout("")
        .stderr("");
}

#[test]
fn o_changes_nothing_with_c_l_or_q() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish, two fish\ntwo birds\nred fish\n").unwrap();
    // The count is of lines, not of parts.
    minigrep(&dir)
        .args(["-o", "-c", "fish", "a.txt"])
        .assert()
        .success()
        .stdout("2\n")
        .stderr("");
    minigrep(&dir)
        .args(["-o", "-c", "-v", "fish", "a.txt"])
        .assert()
        .success()
        .stdout("1\n")
        .stderr("");
    minigrep(&dir)
        .args(["-o", "-l", "fish", "a.txt"])
        .assert()
        .success()
        .stdout("a.txt\n")
        .stderr("");
    minigrep(&dir)
        .args(["-o", "-q", "fish", "a.txt"])
        .assert()
        .success()
        .stdout("")
        .stderr("");
}

#[test]
fn o_works_under_a_folder() {
    let dir = dir();
    fs::create_dir_all(dir.path().join("tree/sub")).unwrap();
    fs::write(dir.path().join("tree/sub/b.txt"), "cat\nblue fish\n").unwrap();
    fs::write(dir.path().join("tree/a.txt"), "one fish, two fish\n").unwrap();
    minigrep(&dir)
        .args(["-r", "-o", "-n", "[a-z]+ fish", "tree"])
        .assert()
        .success()
        .stdout("tree/a.txt:1:one fish\ntree/a.txt:1:two fish\ntree/sub/b.txt:2:blue fish\n")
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
