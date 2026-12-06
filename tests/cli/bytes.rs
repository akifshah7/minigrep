//! Output is compared as bytes. The string checks in `predicates` only work
//! on valid UTF-8.

use std::fs;

use crate::util::{dir, minigrep};

/// Runs minigrep on a file with this content and returns the exit code and
/// stdout. stderr must be empty.
fn search(args: &[&str], content: &[u8]) -> (Option<i32>, Vec<u8>) {
    let dir = dir();
    fs::write(dir.path().join("input"), content).unwrap();
    let output = minigrep(&dir).args(args).arg("input").output().unwrap();
    assert_eq!(output.stderr, b"");
    (output.status.code(), output.stdout)
}

#[test]
fn invalid_utf8_and_crlf_come_out_exactly_as_they_went_in() {
    let content: &[u8] = b"caf\xe9 au lait\r\n\
        \xff\xfe starts with invalid bytes\n\
        plain line\r\n\
        \r\n\
        \n\
        cut-off sequence \xe2\x82\r\n\
        overlong \xc0\xaf and a lone \x80 byte\n\
        carriage \r return inside\r\n";
    // The empty pattern matches every line, so the output is the whole file.
    let (code, stdout) = search(&[""], content);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, content);
}

#[test]
fn matching_lines_keep_their_invalid_bytes() {
    let content = b"one fish \xff\r\nno match \xfe\r\n\xe9 two fish\n\x80\x81 birds\n";
    let (code, stdout) = search(&["fish"], content);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, b"one fish \xff\r\n\xe9 two fish\n");

    let (_, stdout) = search(&["-n", "-i", "FISH"], content);
    assert_eq!(stdout, b"1:one fish \xff\r\n3:\xe9 two fish\n");
}

#[test]
fn wildcard_does_not_match_an_invalid_byte_unless_the_pattern_goes_by_bytes() {
    let content = b"one f\xffsh\ntwo fish \xff\n";
    let (code, stdout) = search(&["f.sh"], content);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, b"two fish \xff\n");

    let (code, stdout) = search(&["f(?-u:.)sh"], content);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, content);
}

#[test]
#[cfg(unix)]
fn fixed_strings_pattern_that_is_not_utf8_is_searched_for_as_its_bytes() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let dir = dir();
    let content = b"un caf\xe9.\r\nun caf\xe9s\nun caf\xc3\xa9.\n";
    fs::write(dir.path().join("input"), content).unwrap();
    let output = minigrep(&dir)
        .arg("-F")
        .arg(OsStr::from_bytes(b"caf\xe9."))
        .arg("input")
        .output()
        .unwrap();
    assert_eq!(output.stderr, b"");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, b"un caf\xe9.\r\n");
}

#[test]
fn end_of_line_matches_before_lf_and_not_before_crlf() {
    let content = b"one fish\r\ntwo fish\nfish three\r\n";
    let (code, stdout) = search(&["fish$"], content);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, b"two fish\n");
    // The `\r` is the last character of its line, and can be matched.
    for pattern in [r"fish\r$", "fish.$", r"fish\s$"] {
        let (code, stdout) = search(&[pattern], content);
        assert_eq!(code, Some(0), "{pattern}");
        assert_eq!(stdout, b"one fish\r\n", "{pattern}");
    }
}

#[test]
fn file_with_crlf_line_endings_has_no_line_that_ends_in_its_last_letter() {
    let content = b"name\r\nother\r\n";
    assert_eq!(search(&["name$"], content), (Some(1), Vec::new()));
    assert_eq!(search(&["-c", "name$"], content), (Some(1), b"0\n".to_vec()));
    let (code, stdout) = search(&["-v", "name$"], content);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, content);
    let (code, stdout) = search(&["^name"], content);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, b"name\r\n");
}

#[test]
fn last_line_without_a_line_ending_is_searched_and_printed_with_a_newline() {
    let (code, stdout) = search(&["-n", "fish$"], b"one bird\ntwo fish");
    assert_eq!(code, Some(0));
    assert_eq!(stdout, b"2:two fish\n");
}

#[test]
fn carriage_return_with_no_line_feed_after_it_is_part_of_the_line() {
    let content = b"one fish\r";
    assert_eq!(search(&["fish$"], content), (Some(1), Vec::new()));
    let (code, stdout) = search(&[r"fish\r$"], content);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, b"one fish\r\n");
}

// A part is printed with the bytes it has, followed by `\n`. The `\r` of a
// line that ends in `\r\n` is printed only with a part that reaches it.
#[test]
fn o_prints_the_parts_exactly_and_ends_each_with_a_newline() {
    let content: &[u8] = b"caf\xe9 fish \xff\xfe fish\r\nred fish\nlast fish";
    let (code, stdout) = search(&["-o", r"(?-u:[^ ]+) fish"], content);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, b"caf\xe9 fish\n\xff\xfe fish\nred fish\nlast fish\n");
    // `.` is one valid character, so a part ends before a byte that is not.
    let (code, stdout) = search(&["-o", ".+"], b"ab\xffcd\r\n");
    assert_eq!(code, Some(0));
    assert_eq!(stdout, b"ab\ncd\r\n");
}

#[test]
fn o_prints_no_part_of_a_binary_file() {
    let dir = dir();
    fs::write(dir.path().join("a.bin"), b"one fish\n\0\n").unwrap();
    minigrep(&dir)
        .args(["-o", "fish", "a.bin"])
        .assert()
        .code(0)
        .stdout("")
        .stderr(binary_file_matches("a.bin"));
}

#[test]
fn empty_file_has_no_lines_to_match() {
    assert_eq!(search(&[""], b""), (Some(1), Vec::new()));
    assert_eq!(search(&["^$"], b""), (Some(1), Vec::new()));
}

#[test]
fn line_of_only_a_carriage_return_is_not_an_empty_line() {
    let (code, stdout) = search(&["-n", "^$"], b"\n\r\n\n");
    assert_eq!(code, Some(0));
    assert_eq!(stdout, b"1:\n3:\n");
}

// Linux file names are any bytes. Other systems may refuse this one.
#[test]
#[cfg(target_os = "linux")]
fn file_name_that_is_not_utf8_is_printed_exactly() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let dir = dir();
    let name = OsStr::from_bytes(b"caf\xe9.txt");
    fs::write(dir.path().join(name), "one fish\n").unwrap();
    fs::write(dir.path().join("b.txt"), "red fish\n").unwrap();
    let output = minigrep(&dir)
        .arg("fish")
        .arg(name)
        .arg("b.txt")
        .output()
        .unwrap();
    assert_eq!(output.stderr, b"");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, b"caf\xe9.txt:one fish\nb.txt:red fish\n");
}

#[test]
fn standard_input_comes_out_exactly_as_it_went_in() {
    let content: &[u8] = b"caf\xe9 au lait\r\n\xff\xfe\n\r\nno line ending \x80";
    let dir = dir();
    for args in [&[""][..], &["", "-"]] {
        let output = minigrep(&dir)
            .args(args)
            .write_stdin(content)
            .output()
            .unwrap();
        assert_eq!(output.stderr, b"", "{args:?}");
        assert_eq!(output.status.code(), Some(0), "{args:?}");
        assert_eq!(output.stdout, [content, b"\n"].concat(), "{args:?}");
    }
}

/// What is on stderr for a binary file with a selected line.
fn binary_file_matches(name: &str) -> String {
    format!("minigrep: {name}: binary file matches\n")
}

/// A program file in small: bytes that are not text, with a NUL among them,
/// around text that can be searched for.
const BINARY: &[u8] = b"\x7fELF\x02\x01\x01\0\0\0\x1b[31m\xff one fish\ntwo birds\n\0\xfe fish\n";

#[test]
fn binary_file_that_matches_is_named_and_its_lines_are_not_printed() {
    let dir = dir();
    fs::write(dir.path().join("a.bin"), BINARY).unwrap();
    for flags in [&[][..], &["-n"], &["-i"], &["-F"], &["-v"]] {
        let output = minigrep(&dir)
            .args(flags)
            .args(["fish", "a.bin"])
            .output()
            .unwrap();
        assert_eq!(output.stdout, b"", "{flags:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(stderr, binary_file_matches("a.bin"), "{flags:?}");
        assert_eq!(output.status.code(), Some(0), "{flags:?}");
    }
}

#[test]
fn binary_file_that_does_not_match_prints_nothing() {
    let dir = dir();
    fs::write(dir.path().join("a.bin"), BINARY).unwrap();
    minigrep(&dir)
        .args(["cats", "a.bin"])
        .assert()
        .code(1)
        .stdout("")
        .stderr("");
}

// A NUL that comes later than a matching line still makes the file binary,
// as long as it is in the first chunk read. The first chunk of a file is its
// first 8 KiB.
#[test]
fn nul_within_the_first_chunk_makes_the_whole_file_binary() {
    let dir = dir();
    let mut content = b"one fish\n".to_vec();
    content.extend_from_slice(&b"filler\n".repeat(1000));
    content.truncate(8191);
    content.extend_from_slice(b"\0\nred fish\n");
    fs::write(dir.path().join("a.bin"), content).unwrap();
    minigrep(&dir)
        .args(["fish", "a.bin"])
        .assert()
        .code(0)
        .stdout("")
        .stderr(binary_file_matches("a.bin"));
}

// Past the first chunk the file is text until the first line with a NUL.
// The lines before it are printed, and none from there on.
#[test]
fn nul_after_the_first_chunk_makes_the_file_binary_from_there_on() {
    let dir = dir();
    let mut content = b"one fish\n".to_vec();
    content.extend_from_slice(&b"filler\n".repeat(2000));
    content.extend_from_slice(b"two fish\nNUL \0 fish\nred fish\n");
    fs::write(dir.path().join("late.bin"), content).unwrap();
    minigrep(&dir)
        .args(["-n", "fish", "late.bin"])
        .assert()
        .code(0)
        .stdout("1:one fish\n2002:two fish\n")
        .stderr(binary_file_matches("late.bin"));
    // No selected line from the NUL on: the file was text as far as it went.
    minigrep(&dir)
        .args(["two", "late.bin"])
        .assert()
        .code(0)
        .stdout("two fish\n")
        .stderr("");
}

#[test]
fn binary_file_among_others_is_named_and_the_others_are_searched() {
    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    fs::write(dir.path().join("b.bin"), BINARY).unwrap();
    fs::write(dir.path().join("c.txt"), "red fish\n").unwrap();
    minigrep(&dir)
        .args(["-n", "fish", "a.txt", "b.bin", "c.txt"])
        .assert()
        .code(0)
        .stdout("a.txt:1:one fish\nc.txt:1:red fish\n")
        .stderr(binary_file_matches("b.bin"));
    // The binary file alone is a match too.
    minigrep(&dir)
        .args(["two", "a.txt", "b.bin", "c.txt"])
        .assert()
        .code(0)
        .stdout("")
        .stderr(binary_file_matches("b.bin"));
}

#[test]
fn binary_file_message_comes_after_the_lines_of_the_files_before_it() {
    use crate::util::minigrep_std;

    let dir = dir();
    fs::write(dir.path().join("a.txt"), "one fish\n").unwrap();
    fs::write(dir.path().join("b.bin"), BINARY).unwrap();
    fs::write(dir.path().join("c.txt"), "red fish\n").unwrap();
    let log = dir.path().join("log");
    let both = fs::File::create(&log).unwrap();
    let status = minigrep_std(&dir)
        .args(["fish", "a.txt", "b.bin", "c.txt"])
        .stdout(both.try_clone().unwrap())
        .stderr(both)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    assert_eq!(
        fs::read_to_string(&log).unwrap(),
        "a.txt:one fish\n\
         minigrep: b.bin: binary file matches\n\
         c.txt:red fish\n"
    );
}

// These print no line of the file, so there is nothing to hold back.
#[test]
fn c_l_and_q_take_a_binary_file_as_any_other() {
    let dir = dir();
    fs::write(dir.path().join("a.bin"), BINARY).unwrap();
    fs::write(dir.path().join("b.txt"), "red fish\n").unwrap();
    let cases: [(&[&str], &str); 5] = [
        (&["-c"], "a.bin:2\nb.txt:1\n"),
        (&["-vc"], "a.bin:1\nb.txt:0\n"),
        (&["-l"], "a.bin\nb.txt\n"),
        (&["-vl"], "a.bin\n"),
        (&["-q"], ""),
    ];
    for (flags, expected) in cases {
        minigrep(&dir)
            .args(flags)
            .args(["fish", "a.bin", "b.txt"])
            .assert()
            .code(0)
            .stdout(expected)
            .stderr("");
    }
}

#[test]
fn binary_standard_input_is_named() {
    let dir = dir();
    for args in [&["fish"][..], &["fish", "-"]] {
        minigrep(&dir)
            .args(args)
            .write_stdin(BINARY)
            .assert()
            .code(0)
            .stdout("")
            .stderr(binary_file_matches("(standard input)"));
    }
}

/// A folder `tree` with two text files that match, a binary file that
/// matches and one that does not.
fn write_tree_with_binary_files(dir: &std::path::Path) {
    let tree = dir.join("tree");
    fs::create_dir_all(tree.join("target")).unwrap();
    fs::write(tree.join("a.txt"), "one fish\n").unwrap();
    fs::write(tree.join("target/fish.o"), BINARY).unwrap();
    fs::write(tree.join("target/other.o"), b"\0\0 no match \0").unwrap();
    fs::write(tree.join("z.txt"), "red fish\n").unwrap();
}

// Under a folder a binary file is passed over: it is not searched, and
// nothing is printed for it in any mode, not even a count.
#[test]
fn r_passes_over_the_binary_files_it_finds_under_a_folder() {
    let dir = dir();
    write_tree_with_binary_files(dir.path());
    let cases: [(&[&str], &str); 5] = [
        (&[], "tree/a.txt:one fish\ntree/z.txt:red fish\n"),
        (&["-n"], "tree/a.txt:1:one fish\ntree/z.txt:1:red fish\n"),
        (&["-c"], "tree/a.txt:1\ntree/z.txt:1\n"),
        (&["-l"], "tree/a.txt\ntree/z.txt\n"),
        (&["-q"], ""),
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
}

// `two birds` is in the binary file only.
#[test]
fn r_finds_no_match_when_only_a_binary_file_under_the_folder_has_one() {
    let dir = dir();
    write_tree_with_binary_files(dir.path());
    for flags in [&[][..], &["-l"], &["-q"]] {
        minigrep(&dir)
            .args(flags)
            .args(["-r", "two birds", "tree"])
            .assert()
            .code(1)
            .stdout("")
            .stderr("");
    }
    // With `-v` too: the lines of a binary file are not there to be selected.
    for flags in [&["-r"][..], &["-rv"], &["-rc"], &["-rvc"]] {
        minigrep(&dir)
            .args(flags)
            .args(["fish", "tree/target"])
            .assert()
            .code(1)
            .stdout("")
            .stderr("");
    }
}

#[test]
fn binary_makes_r_search_and_report_the_binary_files_under_a_folder() {
    let dir = dir();
    write_tree_with_binary_files(dir.path());
    minigrep(&dir)
        .args(["-r", "--binary", "fish", "tree"])
        .assert()
        .code(0)
        .stdout("tree/a.txt:one fish\ntree/z.txt:red fish\n")
        .stderr(binary_file_matches("tree/target/fish.o"));
    minigrep(&dir)
        .args(["-r", "--binary", "two birds", "tree"])
        .assert()
        .code(0)
        .stdout("")
        .stderr(binary_file_matches("tree/target/fish.o"));
    // The other kinds of output take them as any other file again.
    let cases: [(&[&str], &str); 2] = [
        (
            &["-c"],
            "tree/a.txt:1\ntree/target/fish.o:2\ntree/target/other.o:0\ntree/z.txt:1\n",
        ),
        (&["-l"], "tree/a.txt\ntree/target/fish.o\ntree/z.txt\n"),
    ];
    for (flags, expected) in cases {
        minigrep(&dir)
            .args(flags)
            .args(["-r", "--binary", "fish", "tree"])
            .assert()
            .code(0)
            .stdout(expected)
            .stderr("");
    }
}

// What is asked for by name is searched and reported, with `-r` or without.
#[test]
fn r_reports_a_binary_file_that_is_named_on_the_command_line() {
    let dir = dir();
    write_tree_with_binary_files(dir.path());
    minigrep(&dir)
        .args(["-r", "fish", "tree/target/fish.o"])
        .assert()
        .code(0)
        .stdout("")
        .stderr(binary_file_matches("tree/target/fish.o"));
    minigrep(&dir)
        .args(["-r", "fish", "tree/target/fish.o", "tree"])
        .assert()
        .code(0)
        .stdout("tree/a.txt:one fish\ntree/z.txt:red fish\n")
        .stderr(binary_file_matches("tree/target/fish.o"));
    minigrep(&dir)
        .args(["-rc", "fish", "tree/target", "tree/target/fish.o"])
        .assert()
        .code(0)
        .stdout("tree/target/fish.o:2\n")
        .stderr("");
    minigrep(&dir)
        .args(["-r", "fish", "-"])
        .write_stdin(BINARY)
        .assert()
        .code(0)
        .stdout("")
        .stderr(binary_file_matches("(standard input)"));
}

// Past the first chunk such a file is text until the first line with a NUL.
// Under a folder the search of it ends there, with no message.
#[test]
fn r_searches_a_file_that_turns_binary_later_up_to_there() {
    let dir = dir();
    let mut content = b"one fish\n".to_vec();
    content.extend_from_slice(&b"filler\n".repeat(2000));
    content.extend_from_slice(b"two fish\nNUL \0 fish\nred fish\n");
    fs::create_dir(dir.path().join("tree")).unwrap();
    fs::write(dir.path().join("tree/late.bin"), content).unwrap();
    minigrep(&dir)
        .args(["-rn", "fish", "tree"])
        .assert()
        .code(0)
        .stdout("tree/late.bin:1:one fish\ntree/late.bin:2002:two fish\n")
        .stderr("");
    minigrep(&dir)
        .args(["-rn", "red", "tree"])
        .assert()
        .code(1)
        .stdout("")
        .stderr("");
    minigrep(&dir)
        .args(["-rn", "--binary", "fish", "tree"])
        .assert()
        .code(0)
        .stdout("tree/late.bin:1:one fish\ntree/late.bin:2002:two fish\n")
        .stderr(binary_file_matches("tree/late.bin"));
}

#[test]
fn binary_changes_nothing_without_r() {
    let dir = dir();
    fs::write(dir.path().join("a.bin"), BINARY).unwrap();
    for flags in [&[][..], &["--binary"]] {
        minigrep(&dir)
            .args(flags)
            .args(["fish", "a.bin"])
            .assert()
            .code(0)
            .stdout("")
            .stderr(binary_file_matches("a.bin"));
    }
}

// Only a NUL makes a file binary. Text in an encoding that is not UTF-8 is
// still found and printed as it is.
#[test]
fn file_that_is_not_utf8_and_has_no_nul_is_not_binary() {
    let (code, stdout) = search(&["fish"], b"caf\xe9 fish \x1b[0m\x01\n");
    assert_eq!(code, Some(0));
    assert_eq!(stdout, b"caf\xe9 fish \x1b[0m\x01\n");
}
