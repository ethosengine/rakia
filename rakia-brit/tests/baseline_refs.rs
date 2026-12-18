use rakia_brit::baselines;
use std::fs;
use std::process::Command;
use tempfile::TempDir;

/// Create a minimal git repo with one commit for testing.
///
/// Note: `git` CLI is used here for test fixture setup only.
/// Production code uses gix exclusively.
fn init_repo() -> (TempDir, String) {
    let dir = TempDir::new().unwrap();
    let path = dir.path();

    Command::new("git").arg("init").arg(path).output().unwrap();
    Command::new("git")
        .args(["-C"])
        .arg(path)
        .args(["config", "user.email", "test@example.com"])
        .output()
        .unwrap();
    Command::new("git")
        .args(["-C"])
        .arg(path)
        .args(["config", "user.name", "Test"])
        .output()
        .unwrap();

    fs::write(path.join("README"), "hello").unwrap();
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

    let output = Command::new("git")
        .args(["-C"])
        .arg(path)
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    let sha = String::from_utf8(output.stdout).unwrap().trim().to_string();

    (dir, sha)
}

#[test]
fn read_returns_none_for_unset_baseline() {
    let (dir, _) = init_repo();
    let result = baselines::read_baseline(dir.path(), "nonexistent-pipeline").unwrap();
    assert_eq!(result, None);
}

#[test]
fn write_then_read_roundtrip() {
    let (dir, sha) = init_repo();
    baselines::write_baseline(dir.path(), "test-pipeline", &sha).unwrap();

    let read = baselines::read_baseline(dir.path(), "test-pipeline").unwrap();
    assert_eq!(read, Some(sha));
}

#[test]
fn overwrite_baseline_replaces_value() {
    let (dir, sha1) = init_repo();
    baselines::write_baseline(dir.path(), "test-pipeline", &sha1).unwrap();

    // Add a second commit so we have a different sha to write
    fs::write(dir.path().join("extra"), "more").unwrap();
    Command::new("git")
        .args(["-C"])
        .arg(dir.path())
        .args(["add", "."])
        .output()
        .unwrap();
    Command::new("git")
        .args(["-C"])
        .arg(dir.path())
        .args(["commit", "-m", "second"])
        .output()
        .unwrap();
    let output = Command::new("git")
        .args(["-C"])
        .arg(dir.path())
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    let sha2 = String::from_utf8(output.stdout).unwrap().trim().to_string();

    baselines::write_baseline(dir.path(), "test-pipeline", &sha2).unwrap();
    let read = baselines::read_baseline(dir.path(), "test-pipeline").unwrap();
    assert_eq!(read, Some(sha2));
}

#[test]
fn migrate_from_json() {
    let (dir, sha) = init_repo();
    let json_path = dir.path().join("baselines.json");
    let json_content = format!(
        r#"{{"pipelines": {{"alpha": {{"lastSuccessfulCommit": "{sha}"}}, "beta": {{"lastSuccessfulCommit": "{sha}"}}}}}}"#,
    );
    fs::write(&json_path, json_content).unwrap();

    let migrated = baselines::migrate_baselines(dir.path(), &json_path).unwrap();
    assert_eq!(migrated.len(), 2);
    assert!(migrated.contains(&"alpha".to_string()));
    assert!(migrated.contains(&"beta".to_string()));

    let read_alpha = baselines::read_baseline(dir.path(), "alpha").unwrap();
    assert_eq!(read_alpha, Some(sha.clone()));

    let read_beta = baselines::read_baseline(dir.path(), "beta").unwrap();
    assert_eq!(read_beta, Some(sha));
}

#[test]
fn migrate_rejects_malformed_json() {
    let (dir, _) = init_repo();
    let json_path = dir.path().join("bad.json");
    fs::write(&json_path, "not json").unwrap();

    let result = baselines::migrate_baselines(dir.path(), &json_path);
    assert!(result.is_err(), "malformed JSON should error");
}

#[test]
fn migrate_skips_entries_without_commit() {
    let (dir, sha) = init_repo();
    let json_path = dir.path().join("baselines.json");
    // "gamma" is missing the lastSuccessfulCommit field
    let json_content = format!(
        r#"{{"pipelines": {{"alpha": {{"lastSuccessfulCommit": "{sha}"}}, "gamma": {{"someOtherField": "ignored"}}}}}}"#,
    );
    fs::write(&json_path, json_content).unwrap();

    let migrated = baselines::migrate_baselines(dir.path(), &json_path).unwrap();
    assert_eq!(migrated, vec!["alpha"]);
    assert_eq!(baselines::read_baseline(dir.path(), "gamma").unwrap(), None);
}

#[test]
fn symbolic_baseline_is_an_error_instead_of_a_missing_commit() {
    let (dir, _) = init_repo();
    let refs = dir.path().join(".git/refs/notes/rakia/baselines");
    fs::create_dir_all(&refs).unwrap();
    fs::write(refs.join("symbolic"), "ref: refs/heads/other\n").unwrap();
    assert!(matches!(
        baselines::read_baseline(dir.path(), "symbolic"),
        Err(baselines::BaselineError::Ref(_))
    ));
}
