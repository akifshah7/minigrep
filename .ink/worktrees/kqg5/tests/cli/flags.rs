use std::fs;

use crate::util::{dir, minigrep};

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
