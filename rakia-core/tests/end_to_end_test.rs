//! End-to-end: changed files -> constellation -> affected -> topological plan.

use rakia_core::constellation::{build_constellation, plan_from_changes};
use rakia_core::manifest::BuildManifest;
use std::path::PathBuf;

fn all_manifests() -> Vec<(PathBuf, BuildManifest)> {
    let manifests_json = vec![
        (
            "elohim/holochain/dna/build-manifest.json",
            r#"{"manifestVersion":"1.0","pipeline":"elohim-holochain","description":"DNA","steps":{"build-dna-wasm":{"description":"WASM","inputs":{"sources":["elohim/holochain/dna/**"],"buildProcess":[]},"outputs":{"artifacts":["dna-wasm"],"verify":null},"depends":[],"executor":{}},"build-happ":{"description":"hApp","inputs":{"sources":["elohim/holochain/dna/**"],"buildProcess":[]},"outputs":{"artifacts":["elohim.happ"],"verify":null},"depends":["build-dna-wasm"],"executor":{}}}}"#,
        ),
        (
            "elohim/holochain/build-manifest.json",
            r#"{"manifestVersion":"1.0","pipeline":"elohim-edge","description":"Edge","steps":{"cargo-build-doorway":{"description":"Doorway","inputs":{"sources":["doorway/**"],"buildProcess":[]},"outputs":{"artifacts":["doorway"],"verify":null},"depends":[],"executor":{}},"cargo-build-storage":{"description":"Storage","inputs":{"sources":["elohim/elohim-storage/**"],"buildProcess":[]},"outputs":{"artifacts":["storage"],"verify":null},"depends":[],"executor":{}},"build-edge-image":{"description":"Edge image","inputs":{"sources":["elohim/holochain/**"],"buildProcess":[]},"outputs":{"artifacts":["edge-image"],"verify":null},"depends":["cargo-build-doorway","cargo-build-storage","elohim-holochain:build-happ"],"executor":{}}}}"#,
        ),
        (
            "app/elohim-app/build-manifest.json",
            r#"{"manifestVersion":"1.0","pipeline":"elohim","description":"App","steps":{"build-angular":{"description":"Angular","inputs":{"sources":["app/elohim-app/src/**"],"buildProcess":[]},"outputs":{"artifacts":["elohim-app-dist"],"verify":null},"depends":["elohim-sophia:build-sophia-umd"],"executor":{}},"build-site-image":{"description":"Image","inputs":{"sources":["app/elohim-app/images/**"],"buildProcess":[]},"outputs":{"artifacts":["site-image"],"verify":null},"depends":["build-angular"],"executor":{}}}}"#,
        ),
        (
            "genesis/build-manifest.json",
            r#"{"manifestVersion":"1.0","pipeline":"elohim-genesis","description":"Genesis","steps":{"seed-content":{"description":"Seed","inputs":{"sources":["genesis/seeder/**"],"buildProcess":[]},"outputs":{"artifacts":[],"verify":null},"depends":["elohim:build-site-image","elohim-edge:build-edge-image"],"executor":{}}}}"#,
        ),
        (
            "sophia/build-manifest.json",
            r#"{"manifestVersion":"1.0","pipeline":"elohim-sophia","description":"Sophia","steps":{"build-sophia-umd":{"description":"Sophia UMD","inputs":{"sources":["sophia/packages/**"],"buildProcess":[]},"outputs":{"artifacts":["sophia-umd"],"verify":null},"depends":[],"executor":{}}}}"#,
        ),
    ];
    manifests_json
        .into_iter()
        .map(|(p, j)| (PathBuf::from(p), serde_json::from_str(j).unwrap()))
        .collect()
}

#[test]
fn doorway_change_cascades_to_edge_image_and_genesis() {
    let manifests = all_manifests();
    let constellation = build_constellation(&manifests).unwrap();

    let changed = vec!["doorway/doorway-service/src/main.rs".to_string()];
    let plan = plan_from_changes(&constellation, &changed).unwrap();

    let all: Vec<&str> = plan
        .levels
        .iter()
        .flat_map(|l| l.iter().map(|(s, _)| s.qualified_name.as_str()))
        .collect();

    // doorway change -> cargo-build-doorway -> build-edge-image -> seed-content
    assert!(all.contains(&"elohim-edge:cargo-build-doorway"));
    assert!(all.contains(&"elohim-edge:build-edge-image"));
    assert!(all.contains(&"elohim-genesis:seed-content"));

    // doorway change should NOT trigger storage or dna
    assert!(!all.contains(&"elohim-edge:cargo-build-storage"));
    assert!(!all.contains(&"elohim-holochain:build-dna-wasm"));
}

#[test]
fn levels_respect_dependency_ordering() {
    let manifests = all_manifests();
    let constellation = build_constellation(&manifests).unwrap();

    let changed = vec!["elohim/holochain/dna/lamad/src/lib.rs".to_string()];
    let plan = plan_from_changes(&constellation, &changed).unwrap();

    // Verify ordering: leaves before dependents
    let flat: Vec<&str> = plan
        .levels
        .iter()
        .flat_map(|l| l.iter().map(|(s, _)| s.qualified_name.as_str()))
        .collect();

    let dna_pos = flat.iter().position(|&s| s == "elohim-holochain:build-dna-wasm");
    let happ_pos = flat.iter().position(|&s| s == "elohim-holochain:build-happ");
    let edge_pos = flat.iter().position(|&s| s == "elohim-edge:build-edge-image");

    assert!(dna_pos.is_some());
    assert!(happ_pos.is_some());
    assert!(edge_pos.is_some());
    assert!(dna_pos.unwrap() < happ_pos.unwrap());
    assert!(happ_pos.unwrap() < edge_pos.unwrap());
}
