//! Colour: `--color`, and which pieces of the output get which colour.
//!
//! The tests see piped output only. That `auto` colours on a terminal is not
//! covered here.

use std::fs;

use crate::util::{dir, minigrep};

// What is written before each kind of piece, and after every one of them.
const FILE: &str = "\x1b[35m";
const NUMBER: &str = "\x1b[32m";
const SEPARATOR: &str = "\x1b[36m";
const MATCH: &str = "\x1b[1m\x1b[31m";
const END: &str = "\x1b[0m";

/// A folder with `rhyme.txt` in it, which has `fish` twice on line 1 and
/// once on line 3 of five.
fn rhyme() -> tempfile::TempDir {
    let dir = dir();
    let content = "one fish, two fish\ntwo birds\nred fish\nfrog\nnewt\n";
    fs::write(dir.path().join("rhyme.txt"), content).unwrap();
    dir
}

/// What minigrep prints for `fish` in `rhyme.txt` with colours and `flags`.
fn colored(flags: &[&str]) -> String {
    let dir = rhyme();
    let output = minigrep(&dir)
        .arg("--color=always")
        .args(flags)
        .args(["fish", "rhyme.txt"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{flags:?}");
    assert_eq!(output.stderr, b"", "{flags:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn output_that_is_not_a_terminal_is_not_colored_unless_asked_for() {
    let dir = rhyme();
    let plain = "rhyme.txt:1:one fish, two fish\nrhyme.txt:3:red fish\n";
    for flags in [&[][..], &["--color"], &["--color=auto"], &["--colour=auto"]] {
        minigrep(&dir)
            .args(flags)
            .args(["-n", "fish", "rhyme.txt", "missing.txt"])
            .assert()
            .code(2)
            .stdout(plain)
            .stderr("minigrep: missing.txt: No such file or directory\n");
    }
}

#[test]
fn color_never_prints_no_escapes() {
    let dir = rhyme();
    minigrep(&dir)
        .args(["--color=never", "-n", "-C", "1", "fish", "rhyme.txt", "rhyme.txt"])
        .assert()
        .success()
        .stdout(
            "rhyme.txt:1:one fish, two fish\nrhyme.txt-2-two birds\n\
             rhyme.txt:3:red fish\nrhyme.txt-4-frog\n--\n\
             rhyme.txt:1:one fish, two fish\nrhyme.txt-2-two birds\n\
             rhyme.txt:3:red fish\nrhyme.txt-4-frog\n",
        )
        .stderr("");
}

#[test]
fn color_always_colors_the_parts_that_match() {
    assert_eq!(
        colored(&[]),
        format!("one {MATCH}fish{END}, two {MATCH}fish{END}\nred {MATCH}fish{END}\n")
    );
    // Also with the other spelling, and whatever the environment says.
    let dir = rhyme();
    minigrep(&dir)
        .args(["--colour=always", "red", "rhyme.txt"])
        .env("NO_COLOR", "1")
        .env("TERM", "dumb")
        .assert()
        .success()
        .stdout(format!("{MATCH}red{END} fish\n"))
        .stderr("");
}

// With `-w` a part is a whole word, and the word inside a longer one is
// not coloured.
#[test]
fn color_always_colors_whole_words_with_w() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "fish, catfish, fish\ncatfish\n").unwrap();
    minigrep(&dir)
        .args(["--color=always", "-w", "fish", "a.txt"])
        .assert()
        .success()
        .stdout(format!("{MATCH}fish{END}, catfish, {MATCH}fish{END}\n"))
        .stderr("");
}

// With `-x` the part is the line.
#[test]
fn color_always_colors_the_whole_line_with_x() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "fish\none fish\ntwo fish\n").unwrap();
    minigrep(&dir)
        .args(["--color=always", "-x", "fish|one .*", "a.txt"])
        .assert()
        .success()
        .stdout(format!("{MATCH}fish{END}\n{MATCH}one fish{END}\n"))
        .stderr("");
}

#[test]
fn the_last_color_flag_counts() {
    let dir = rhyme();
    minigrep(&dir)
        .args(["--color=always", "--color=never", "red", "rhyme.txt"])
        .assert()
        .success()
        .stdout("red fish\n");
    minigrep(&dir)
        .args(["--color=never", "--color=always", "red", "rhyme.txt"])
        .assert()
        .success()
        .stdout(format!("{MATCH}red{END} fish\n"));
}

#[test]
fn file_name_line_number_and_separators_are_colored() {
    let dir = rhyme();
    let file = format!("{FILE}rhyme.txt{END}");
    let colon = format!("{SEPARATOR}:{END}");
    minigrep(&dir)
        .args(["--color=always", "-n", "red", "rhyme.txt", "-"])
        .write_stdin("red\n")
        .assert()
        .success()
        .stdout(format!(
            "{file}{colon}{NUMBER}3{END}{colon}{MATCH}red{END} fish\n\
             {FILE}(standard input){END}{colon}{NUMBER}1{END}{colon}{MATCH}red{END}\n"
        ))
        .stderr("");
}

#[test]
fn context_lines_have_a_colored_prefix_and_no_colored_text() {
    let dash = format!("{SEPARATOR}-{END}");
    let colon = format!("{SEPARATOR}:{END}");
    assert_eq!(
        colored(&["-n", "-A", "1"]),
        format!(
            "{NUMBER}1{END}{colon}one {MATCH}fish{END}, two {MATCH}fish{END}\n\
             {NUMBER}2{END}{dash}two birds\n\
             {NUMBER}3{END}{colon}red {MATCH}fish{END}\n\
             {NUMBER}4{END}{dash}frog\n"
        )
    );
}

#[test]
fn separator_between_groups_is_colored() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\nfrog\nnewt\nred fish\n").unwrap();
    minigrep(&dir)
        .args(["--color=always", "-A", "0", "fish", "a.txt"])
        .assert()
        .success()
        .stdout(format!(
            "one {MATCH}fish{END}\n{SEPARATOR}--{END}\nred {MATCH}fish{END}\n"
        ))
        .stderr("");
}

// As in grep, a selected line is one that does not match with `-v`, and has
// nothing to colour. The lines around it are ones that match, and what
// matches in them is coloured.
#[test]
fn v_colors_no_text_of_a_selected_line_and_the_parts_that_match_of_a_context_line() {
    let colon = format!("{SEPARATOR}:{END}");
    let dash = format!("{SEPARATOR}-{END}");
    assert_eq!(
        colored(&["-v", "-n"]),
        format!(
            "{NUMBER}2{END}{colon}two birds\n{NUMBER}4{END}{colon}frog\n\
             {NUMBER}5{END}{colon}newt\n"
        )
    );
    assert_eq!(
        colored(&["-v", "-n", "-C", "1"]),
        format!(
            "{NUMBER}1{END}{dash}one {MATCH}fish{END}, two {MATCH}fish{END}\n\
             {NUMBER}2{END}{colon}two birds\n\
             {NUMBER}3{END}{dash}red {MATCH}fish{END}\n\
             {NUMBER}4{END}{colon}frog\n\
             {NUMBER}5{END}{colon}newt\n"
        )
    );
}

#[test]
fn o_colors_each_part_and_its_prefix() {
    let colon = format!("{SEPARATOR}:{END}");
    let part = |number| format!("{NUMBER}{number}{END}{colon}{MATCH}fish{END}\n");
    assert_eq!(colored(&["-o", "-n"]), format!("{}{}{}", part(1), part(1), part(3)));
    assert_eq!(colored(&["-o"]), format!("{MATCH}fish{END}\n").repeat(3));
}

#[test]
fn c_and_l_color_the_file_name() {
    let dir = rhyme();
    minigrep(&dir)
        .args(["--color=always", "-c", "fish", "rhyme.txt", "rhyme.txt"])
        .assert()
        .success()
        .stdout(format!("{FILE}rhyme.txt{END}{SEPARATOR}:{END}2\n").repeat(2))
        .stderr("");
    assert_eq!(colored(&["-c"]), "2\n");
    assert_eq!(colored(&["-l"]), format!("{FILE}rhyme.txt{END}\n"));
    assert_eq!(colored(&["-q"]), "");
}

#[test]
fn messages_are_not_colored() {
    let dir = rhyme();
    fs::write(dir.path().join("a.bin"), b"fish\0\n").unwrap();
    minigrep(&dir)
        .args(["--color=always", "fish", "missing.txt", "a.bin"])
        .assert()
        .code(2)
        .stdout("")
        .stderr(
            "minigrep: missing.txt: No such file or directory\n\
             minigrep: a.bin: binary file matches\n",
        );
}

#[test]
fn color_that_is_not_one_of_the_three_is_wrong_usage() {
    let dir = rhyme();
    minigrep(&dir)
        .args(["--color=sometimes", "fish", "rhyme.txt"])
        .assert()
        .code(2)
        .stdout("")
        .stderr(
            "minigrep: invalid value 'sometimes' for '--color[=<WHEN>]' \
             [possible values: auto, always, never]; try 'minigrep --help'\n",
        );
}

#[test]
fn color_without_a_value_leaves_the_next_word_as_the_pattern() {
    let dir = rhyme();
    fs::write(dir.path().join("always"), "red fish\n").unwrap();
    minigrep(&dir)
        .args(["--color", "always", "rhyme.txt"])
        .assert()
        .code(1)
        .stdout("")
        .stderr("");
}
