use rakia_core::discover::discover_manifests;
use std::fs;
use tempfile::TempDir;

#[test]
fn discovers_manifest_files() {
    let dir = TempDir::new().unwrap();
    let sub = dir.path().join("project-a");
    fs::create_dir_all(&sub).unwrap();
    fs::write(
        sub.join("build-manifest.json"),
        r#"{
            "manifestVersion": "1.0",
            "pipeline": "test-pipeline",
            "description": "test",
            "steps": {},
            "gate": {},
            "deployment": {}
        }"#,
    )
    .unwrap();

    let manifests = discover_manifests(dir.path()).unwrap();
    assert_eq!(manifests.len(), 1);
    assert_eq!(manifests[0].1.pipeline, "test-pipeline");
}

#[test]
fn skips_node_modules_and_git() {
    let dir = TempDir::new().unwrap();
    let nm = dir.path().join("node_modules").join("pkg");
    fs::create_dir_all(&nm).unwrap();
    fs::write(
        nm.join("build-manifest.json"),
        r#"{"manifestVersion":"1.0","pipeline":"skip","description":"","steps":{}}"#,
    )
    .unwrap();

    let manifests = discover_manifests(dir.path()).unwrap();
    assert_eq!(manifests.len(), 0);
}
