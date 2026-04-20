//! Parameterized fixture tests for plan_from_changes.
//!
//! Each `NN-name/` subdirectory under `tests/fixtures/` is a fixture case.
//! The runner loads a frozen constellation from `tests/fixtures/manifests-snapshot/`,
//! then for each case asserts that `plan_from_changes(constellation, changed_paths)`
//! produces exactly the expected set of qualified step names.

use rakia_core::constellation::{build_constellation, plan_from_changes};
use rakia_core::manifest::BuildManifest;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use rakia_core::build_plan::to_build_plan;

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn load_constellation() -> rakia_core::constellation::Constellation {
    let snapshot_dir = fixtures_dir().join("manifests-snapshot");
    let mut manifests = Vec::new();
    for entry in fs::read_dir(&snapshot_dir).expect("read snapshot dir") {
        let entry = entry.expect("read entry");
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let text = fs::read_to_string(&path).expect("read manifest");
        let m: BuildManifest = serde_json::from_str(&text)
            .unwrap_or_else(|e| panic!("parse {path:?}: {e}"));
        manifests.push((path, m));
    }
    build_constellation(&manifests).expect("build constellation from snapshot")
}

#[derive(Deserialize)]
struct ChangedPaths {
    paths: Vec<String>,
}

#[derive(Deserialize)]
struct ExpectedPlan {
    #[serde(rename = "expectedSteps")]
    expected_steps: Vec<String>,
}

fn run_fixture(case_dir: &Path) {
    let changed: ChangedPaths = serde_json::from_str(
        &fs::read_to_string(case_dir.join("changed-paths.json"))
            .unwrap_or_else(|e| panic!("read changed-paths.json in {case_dir:?}: {e}")),
    )
    .expect("parse changed-paths.json");

    let expected: ExpectedPlan = serde_json::from_str(
        &fs::read_to_string(case_dir.join("expected-plan.json"))
            .unwrap_or_else(|e| panic!("read expected-plan.json in {case_dir:?}: {e}")),
    )
    .expect("parse expected-plan.json");

    let constellation = load_constellation();
    let plan = plan_from_changes(&constellation, &changed.paths).expect("plan_from_changes");

    let actual: BTreeSet<String> = plan
        .levels
        .iter()
        .flatten()
        .map(|(step, _)| step.qualified_name.clone())
        .collect();
    let expected_set: BTreeSet<String> = expected.expected_steps.iter().cloned().collect();

    assert_eq!(
        actual,
        expected_set,
        "fixture {} mismatch:\n  actual:   {:?}\n  expected: {:?}",
        case_dir.file_name().unwrap().to_string_lossy(),
        actual,
        expected_set,
    );

    // ALSO verify the BuildPlan output validates against the schema
    let bp = to_build_plan(
        &plan,
        "refs/notes/rakia/baselines/fixture",
        &"a".repeat(40),
        &"b".repeat(40),
        &changed.paths,
        "0.0.0-fixture",
        &BTreeMap::new(),
    );
    let bp_json = serde_json::to_value(&bp).expect("serialize build plan");

    let schema_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../schemas/v1/build-plan.schema.json");
    let schema_text = fs::read_to_string(&schema_path).expect("read schema");
    let schema: serde_json::Value = serde_json::from_str(&schema_text).expect("parse schema");
    let validator = jsonschema::draft202012::new(&schema).expect("compile schema");
    let errs: Vec<String> = validator
        .iter_errors(&bp_json)
        .map(|e| format!("{}: {e}", e.instance_path))
        .collect();
    assert!(
        errs.is_empty(),
        "fixture {} BuildPlan invalid:\n{}",
        case_dir.file_name().unwrap().to_string_lossy(),
        errs.join("\n")
    );
}

#[test]
fn run_all_fixtures() {
    let dir = fixtures_dir();
    let mut found = 0;
    for entry in fs::read_dir(&dir).expect("read fixtures dir") {
        let entry = entry.expect("entry");
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = path.file_name().unwrap().to_string_lossy();
        if name == "manifests-snapshot" {
            continue;
        }
        if !name.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
            continue;
        }
        run_fixture(&path);
        found += 1;
    }
    assert!(
        found >= 8,
        "expected at least 8 fixtures, found {found}"
    );
}
