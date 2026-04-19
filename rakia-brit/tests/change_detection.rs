use rakia_brit::changes;
use std::fs;
use std::process::Command;
use tempfile::TempDir;

/// Set up a minimal git repo for testing.
///
/// Note: the `git` CLI is used here for test-fixture setup only.
/// Production code uses gix exclusively.
fn init_repo_with_commit(file: &str, content: &str) -> (TempDir, String) {
    let dir = TempDir::new().unwrap();
    let path = dir.path();

    Command::new("git").arg("init").arg(path).output().unwrap();
    Command::new("git")
        .args(["-C"])
        .arg(path)
        .args(["config", "user.email", "t@t"])
        .output()
        .unwrap();
    Command::new("git")
        .args(["-C"])
        .arg(path)
        .args(["config", "user.name", "T"])
        .output()
        .unwrap();

    fs::write(path.join(file), content).unwrap();
    Command::new("git")
        .args(["-C"])
        .arg(path)
        .args(["add", "."])
        .output()
        .unwrap();
    Command::new("git")
        .args(["-C"])
        .arg(path)
        .args(["commit", "-m", "initial"])
        .output()
        .unwrap();

    let sha = head_sha(path);
    (dir, sha)
}

fn head_sha(path: &std::path::Path) -> String {
    let output = Command::new("git")
        .args(["-C"])
        .arg(path)
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    String::from_utf8(output.stdout)
        .unwrap()
        .trim()
        .to_string()
}

#[test]
fn changed_paths_rename_emits_both_sides() {
    let (dir, baseline_sha) = init_repo_with_commit("foo.rs", "content");
    let path = dir.path();

    // Rename foo.rs -> bar.rs
    Command::new("git")
        .args(["-C"])
        .arg(path)
        .args(["mv", "foo.rs", "bar.rs"])
        .output()
        .unwrap();
    Command::new("git")
        .args(["-C"])
        .arg(path)
        .args(["commit", "-m", "rename foo to bar"])
        .output()
        .unwrap();
    let head_sha = head_sha(path);

    let changed = changes::changed_paths_since(path, &baseline_sha, &head_sha).unwrap();

    assert!(
        changed.contains(&"foo.rs".to_string()),
        "expected foo.rs (rename source) in {:?}",
        changed
    );
    assert!(
        changed.contains(&"bar.rs".to_string()),
        "expected bar.rs (rename destination) in {:?}",
        changed
    );
}

#[test]
fn changed_paths_modification_emits_path() {
    let (dir, baseline_sha) = init_repo_with_commit("hello.rs", "v1");
    let path = dir.path();

    fs::write(path.join("hello.rs"), "v2").unwrap();
    Command::new("git")
        .args(["-C"])
        .arg(path)
        .args(["add", "."])
        .output()
        .unwrap();
    Command::new("git")
        .args(["-C"])
        .arg(path)
        .args(["commit", "-m", "modify hello"])
        .output()
        .unwrap();
    let head_sha = head_sha(path);

    let changed = changes::changed_paths_since(path, &baseline_sha, &head_sha).unwrap();

    assert!(
        changed.contains(&"hello.rs".to_string()),
        "expected hello.rs in {:?}",
        changed
    );
}
