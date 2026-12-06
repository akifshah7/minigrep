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
fn end_of_line_matches_before_lf_and_before_crlf() {
    let content = b"one fish\r\ntwo fish\nfish three\r\n";
    let (code, stdout) = search(&["fish$"], content);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, b"one fish\r\ntwo fish\n");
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

#[test]
fn empty_file_has_no_lines_to_match() {
    assert_eq!(search(&[""], b""), (Some(1), Vec::new()));
    assert_eq!(search(&["^$"], b""), (Some(1), Vec::new()));
}

#[test]
fn file_of_only_line_endings_has_empty_lines() {
    let (code, stdout) = search(&["-n", "^$"], b"\n\r\n\n");
    assert_eq!(code, Some(0));
    assert_eq!(stdout, b"1:\n2:\r\n3:\n");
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
