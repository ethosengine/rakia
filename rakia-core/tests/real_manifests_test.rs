//! Integration test: validate the constellation against the real Elohim monorepo manifests.
//! Manifest JSON is inlined to keep the test self-contained.
//!
//! Includes a 9th manifest for elohim-sophia (not present in the monorepo proper —
//! sophia is a submodule with no manifest here — but elohim:build-angular depends on it).
//!
//! **Scope of validation:** This test exercises `build_constellation` and `plan_from_changes`
//! against realistic dependency chains. The inlined manifests are distilled to the fields
//! these functions consume (sources, depends, artifacts). All steps include `"executor":{}`
//! (required by the generated type) even though constellation logic does not read it.
//!
//! **Known gap:** The `buildProcess` field is not currently used in change detection
//! (only `source_patterns` trigger step affect). Phase A (schema formalization) may
//! revisit this.

use rakia_core::constellation::{build_constellation, plan_from_changes};
use rakia_core::manifest::BuildManifest;
use std::path::PathBuf;

fn all_manifests() -> Vec<(PathBuf, BuildManifest)> {
    let manifests_json = vec![
        (
            "genesis/orchestrator/build-manifest.json",
            r#"{"manifestVersion":"1.0","pipeline":"elohim-orchestrator","description":"CI orchestrator","steps":{"lint-jenkinsfiles":{"description":"Lint","inputs":{"sources":["**/Jenkinsfile*"],"buildProcess":[]},"outputs":{"artifacts":[],"verify":null},"depends":[],"executor":{}}}}"#,
        ),
        (
            "elohim/holochain/dna/build-manifest.json",
            r#"{"manifestVersion":"1.0","pipeline":"elohim-holochain","description":"DNA","steps":{"build-dna-wasm":{"description":"Build DNA WASM","inputs":{"sources":["elohim/holochain/dna/**"],"buildProcess":[]},"outputs":{"artifacts":["dna-wasm"],"verify":null},"depends":[],"executor":{}},"build-happ":{"description":"Build hApp","inputs":{"sources":["elohim/holochain/dna/**"],"buildProcess":[]},"outputs":{"artifacts":["elohim.happ"],"verify":null},"depends":["build-dna-wasm"],"executor":{}},"schema-dna":{"description":"Schema DNA check","inputs":{"sources":["elohim/holochain/dna/**"],"buildProcess":[]},"outputs":{"artifacts":[],"verify":null},"depends":[],"executor":{}}}}"#,
        ),
        (
            "elohim/holochain/build-manifest.json",
            r#"{"manifestVersion":"1.0","pipeline":"elohim-edge","description":"Edge","steps":{"cargo-build-doorway":{"description":"Build doorway","inputs":{"sources":["doorway/**"],"buildProcess":[]},"outputs":{"artifacts":["doorway"],"verify":null},"depends":[],"executor":{}},"cargo-build-storage":{"description":"Build storage","inputs":{"sources":["elohim/elohim-storage/**"],"buildProcess":[]},"outputs":{"artifacts":["storage"],"verify":null},"depends":[],"executor":{}},"build-edge-image":{"description":"Build edge image","inputs":{"sources":["elohim/holochain/**"],"buildProcess":[]},"outputs":{"artifacts":["edge-image"],"verify":null},"depends":["cargo-build-doorway","cargo-build-storage","elohim-holochain:build-happ"],"executor":{}}}}"#,
        ),
        (
            "app/elohim-app/build-manifest.json",
            r#"{"manifestVersion":"1.0","pipeline":"elohim","description":"Angular app","steps":{"build-angular":{"description":"Build Angular","inputs":{"sources":["app/elohim-app/src/**","app/elohim-library/**","elohim/sdk/**","VERSION"],"buildProcess":["Jenkinsfile"]},"outputs":{"artifacts":["elohim-app-dist"],"verify":null},"depends":["elohim-sophia:build-sophia-umd"],"executor":{}},"build-site-image":{"description":"Build image","inputs":{"sources":["app/elohim-app/images/**"],"buildProcess":["Jenkinsfile"]},"outputs":{"artifacts":["site-image"],"verify":null},"depends":["build-angular"],"executor":{}},"lint-library":{"description":"Lint library","inputs":{"sources":["app/elohim-library/**"],"buildProcess":[]},"outputs":{"artifacts":[],"verify":null},"depends":[],"executor":{}}}}"#,
        ),
        (
            "doorway/doorway-app/build-manifest.json",
            r#"{"manifestVersion":"1.0","pipeline":"elohim-doorway-app","description":"Doorway app","steps":{"build-doorway-app":{"description":"Build doorway app","inputs":{"sources":["doorway/doorway-app/**"],"buildProcess":[]},"outputs":{"artifacts":["doorway-app"],"verify":null},"depends":[],"executor":{}}}}"#,
        ),
        (
            "elohim/elohim-compute/build-manifest.json",
            r#"{"manifestVersion":"1.0","pipeline":"elohim-compute","description":"Compute","steps":{"build-compute":{"description":"Build compute","inputs":{"sources":["elohim/elohim-compute/**"],"buildProcess":[]},"outputs":{"artifacts":["compute"],"verify":null},"depends":[],"executor":{}}}}"#,
        ),
        (
            "genesis/build-manifest.json",
            r#"{"manifestVersion":"1.0","pipeline":"elohim-genesis","description":"Genesis","steps":{"validate-seeds":{"description":"Validate","inputs":{"sources":["genesis/seeder/**"],"buildProcess":[]},"outputs":{"artifacts":[],"verify":null},"depends":[],"executor":{}},"seed-content":{"description":"Seed","inputs":{"sources":["genesis/seeder/**"],"buildProcess":[]},"outputs":{"artifacts":[],"verify":null},"depends":["validate-seeds","elohim:build-site-image","elohim-edge:build-edge-image","elohim-edge:cargo-build-storage"],"executor":{}},"schema-validate":{"description":"Schema","inputs":{"sources":["elohim/sdk/**"],"buildProcess":[]},"outputs":{"artifacts":[],"verify":null},"depends":[],"executor":{}},"schema-codegen":{"description":"Codegen","inputs":{"sources":["elohim/sdk/**"],"buildProcess":[]},"outputs":{"artifacts":[],"verify":null},"depends":[],"executor":{}},"constants-sync":{"description":"Constants","inputs":{"sources":["elohim/sdk/**"],"buildProcess":[]},"outputs":{"artifacts":[],"verify":null},"depends":[],"executor":{}},"lint-a2o":{"description":"Lint A2O","inputs":{"sources":["genesis/a2o/**"],"buildProcess":[]},"outputs":{"artifacts":[],"verify":null},"depends":[],"executor":{}},"gate-genesis":{"description":"Gate","inputs":{"sources":["genesis/**"],"buildProcess":[]},"outputs":{"artifacts":[],"verify":null},"depends":[],"executor":{}}}}"#,
        ),
        (
            "steward/device/build-manifest.json",
            r#"{"manifestVersion":"1.0","pipeline":"elohim-steward","description":"Steward","steps":{"cargo-build-steward":{"description":"Build steward","inputs":{"sources":["steward/**"],"buildProcess":[]},"outputs":{"artifacts":["steward"],"verify":null},"depends":["elohim-holochain:build-happ"],"executor":{}}}}"#,
        ),
        // Test-only stub for sophia (no manifest exists in the monorepo proper — sophia is a submodule)
        (
            "sophia/build-manifest.json",
            r#"{"manifestVersion":"1.0","pipeline":"elohim-sophia","description":"Sophia UMD bundle","steps":{"build-sophia-umd":{"description":"Build sophia UMD","inputs":{"sources":["sophia/packages/**"],"buildProcess":[]},"outputs":{"artifacts":["sophia-umd"],"verify":null},"depends":[],"executor":{}}}}"#,
        ),
    ];

    manifests_json
        .into_iter()
        .map(|(path, json)| {
            let manifest: BuildManifest = serde_json::from_str(json).unwrap();
            (PathBuf::from(path), manifest)
        })
        .collect()
}

#[test]
fn all_manifests_produce_valid_constellation() {
    let manifests = all_manifests();
    let constellation = build_constellation(&manifests).unwrap();
    // 20 real steps + 1 sophia stub = 21 steps total
    assert_eq!(constellation.steps.len(), 21);
}

#[test]
fn no_cycles_in_real_manifests() {
    let manifests = all_manifests();
    // build_constellation checks for cycles internally — if it returns Ok, no cycles
    let constellation = build_constellation(&manifests).unwrap();
    assert!(!constellation.steps.is_empty());
}

#[test]
fn sophia_change_triggers_transitive_chain() {
    let manifests = all_manifests();
    let constellation = build_constellation(&manifests).unwrap();

    let changed = vec!["sophia/packages/core/src/index.ts".to_string()];
    let plan = plan_from_changes(&constellation, &changed).unwrap();

    let all_steps: Vec<&str> = plan
        .levels
        .iter()
        .flat_map(|l| l.iter().map(|(s, _)| s.qualified_name.as_str()))
        .collect();

    // sophia change -> build-sophia-umd -> build-angular -> build-site-image -> seed-content
    assert!(all_steps.contains(&"elohim-sophia:build-sophia-umd"));
    assert!(all_steps.contains(&"elohim:build-angular"));
    assert!(all_steps.contains(&"elohim:build-site-image"));
    assert!(all_steps.contains(&"elohim-genesis:seed-content"));
}

#[test]
fn elohim_app_source_change_triggers_app_chain() {
    let manifests = all_manifests();
    let constellation = build_constellation(&manifests).unwrap();

    let changed = vec!["app/elohim-app/src/main.ts".to_string()];
    let plan = plan_from_changes(&constellation, &changed).unwrap();

    let all_steps: Vec<&str> = plan
        .levels
        .iter()
        .flat_map(|l| l.iter().map(|(s, _)| s.qualified_name.as_str()))
        .collect();

    assert!(all_steps.contains(&"elohim:build-angular"));
    assert!(all_steps.contains(&"elohim:build-site-image"));
    assert!(all_steps.contains(&"elohim-genesis:seed-content"));
}

#[test]
fn dna_change_cascades_through_edge_and_steward() {
    let manifests = all_manifests();
    let constellation = build_constellation(&manifests).unwrap();

    let changed = vec!["elohim/holochain/dna/lamad/src/lib.rs".to_string()];
    let plan = plan_from_changes(&constellation, &changed).unwrap();

    let all_steps: Vec<&str> = plan
        .levels
        .iter()
        .flat_map(|l| l.iter().map(|(s, _)| s.qualified_name.as_str()))
        .collect();

    assert!(all_steps.contains(&"elohim-holochain:build-dna-wasm"));
    assert!(all_steps.contains(&"elohim-holochain:build-happ"));
    assert!(all_steps.contains(&"elohim-edge:build-edge-image"));
    assert!(all_steps.contains(&"elohim-steward:cargo-build-steward"));
}
