//! Binary-level smoke tests: they run the compiled `lac` executable, so they
//! also cover argument parsing and target validation in addition to cleanup.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

struct TestDir(PathBuf);

impl TestDir {
    fn new(prefix: &str) -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after UNIX epoch")
            .as_nanos();
        let path = env::temp_dir().join(format!("{prefix}-{}-{nonce}", std::process::id()));
        fs::create_dir(&path).expect("test directory should be created");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn lac(args: &[&std::ffi::OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lac"))
        .args(args)
        // Keep the log level deterministic regardless of the caller's environment.
        .env_remove("RUST_LOG")
        .output()
        .expect("lac should execute")
}

/// Creates `_minted-paper/`, `paper.aux` and `paper.tex` inside `dir`.
fn create_minted_fixture(dir: &Path) -> (PathBuf, PathBuf, PathBuf) {
    let minted_dir = dir.join("_minted-paper");
    let aux_path = dir.join("paper.aux");
    let tex_path = dir.join("paper.tex");

    fs::create_dir(&minted_dir).expect("minted directory should be created");
    fs::write(&aux_path, "auxiliary data").expect("auxiliary file should be created");
    fs::write(&tex_path, "LaTeX source").expect("source file should be created");

    (minted_dir, aux_path, tex_path)
}

#[test]
fn cleans_inside_a_minted_target_without_removing_the_target() {
    let target = TestDir::new("_minted-target-lac-cli-test");
    let (minted_dir, aux_path, tex_path) = create_minted_fixture(target.path());

    let output = lac(&[
        "--recursive".as_ref(),
        "--no-ignore".as_ref(),
        target.path().as_os_str(),
    ]);

    assert!(
        output.status.success(),
        "lac should succeed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(target.path().is_dir(), "target directory must be preserved");
    assert!(!aux_path.exists(), "auxiliary files should be removed");
    assert!(tex_path.is_file(), "LaTeX source files must be preserved");
    assert!(
        !minted_dir.exists(),
        "matching child directories should be removed"
    );
}

#[test]
fn dry_run_reports_children_but_never_the_minted_target() {
    let target = TestDir::new("_minted-target-lac-cli-dry-run-test");
    let (minted_dir, aux_path, tex_path) = create_minted_fixture(target.path());

    let output = lac(&[
        "--dry-run".as_ref(),
        "--recursive".as_ref(),
        "--no-ignore".as_ref(),
        target.path().as_os_str(),
    ]);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(output.status.success(), "lac should succeed: {stderr}");
    assert!(
        stderr.contains(&format!("Would remove directory: {}", minted_dir.display())),
        "child minted directory should be reported: {stderr}"
    );
    assert!(
        stderr.contains(&format!("Would remove file: {}", aux_path.display())),
        "auxiliary file should be reported: {stderr}"
    );
    assert!(
        !stderr
            .lines()
            .any(|line| line.ends_with(&format!("directory: {}", target.path().display()))),
        "the target itself must never be reported: {stderr}"
    );
    assert!(minted_dir.is_dir() && aux_path.is_file() && tex_path.is_file());
}

#[test]
fn rejects_a_file_as_the_target_and_leaves_it_untouched() {
    let target = TestDir::new("lac-cli-file-target-test");
    let aux_path = target.path().join("paper.aux");
    fs::write(&aux_path, "auxiliary data").expect("auxiliary file should be created");

    let output = lac(&[aux_path.as_os_str()]);

    assert!(!output.status.success(), "a file target should be rejected");
    assert!(aux_path.is_file(), "the file must not be removed");
}
