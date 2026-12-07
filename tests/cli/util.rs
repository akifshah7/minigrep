use assert_cmd::Command;
use tempfile::TempDir;

/// A fresh directory under `target/tmp`, removed when dropped.
///
/// It has an empty `.git` folder in it, which makes it the top of a git
/// repository. `target/tmp` is inside the repository of minigrep itself,
/// and without one the `.gitignore` files of that repository would say
/// which files of a test a folder search leaves out.
pub fn dir() -> TempDir {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    dir
}

/// The minigrep binary, set to run inside `dir`.
pub fn minigrep(dir: &TempDir) -> Command {
    let mut cmd = assert_cmd::cargo::cargo_bin_cmd!("minigrep");
    cmd.current_dir(dir.path());
    for (name, value) in own_home(dir) {
        cmd.env(name, value);
    }
    cmd
}

/// The variables that say where the settings of the user are, set to where
/// a test can put some: `home` in `dir`. A folder search reads the file git
/// has there for what to ignore in every repository, and the one of
/// whoever runs the tests is to play no part.
fn own_home(dir: &TempDir) -> [(&'static str, std::path::PathBuf); 2] {
    let home = dir.path().join("home");
    [("XDG_CONFIG_HOME", home.join(".config")), ("HOME", home)]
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
    cmd.envs(own_home(dir));
    cmd
}
