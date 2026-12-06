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

/// `/dev/full`, opened for writing: every write to it fails.
#[cfg(target_os = "linux")]
pub fn dev_full() -> std::fs::File {
    std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .unwrap()
}

/// Like `minigrep`, as a `std::process::Command`, for tests that hand the
/// binary their own stdout or stderr. `assert_cmd` always pipes both and reads
/// them to the end.
pub fn minigrep_std(dir: &TempDir) -> std::process::Command {
    let mut cmd = std::process::Command::new(assert_cmd::cargo::cargo_bin!("minigrep"));
    cmd.current_dir(dir.path());
    cmd
}
