use assert_cmd::Command;
use tempfile::TempDir;

/// A fresh directory under `target/tmp`, removed when dropped.
pub fn dir() -> TempDir {
    tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap()
}

/// The minigrep binary, set to run inside `dir`.
pub fn minigrep(dir: &TempDir) -> Command {
    let mut cmd = assert_cmd::cargo::cargo_bin_cmd!("minigrep");
    cmd.current_dir(dir.path());
    cmd
}
