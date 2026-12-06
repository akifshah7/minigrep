use crate::util::{dir, minigrep};

// Placeholder until stage 1 gives the binary real behaviour to test.
#[test]
fn runs_and_prints_its_name() {
    let dir = dir();
    minigrep(&dir)
        .assert()
        .success()
        .stdout("minigrep\n")
        .stderr("");
}
