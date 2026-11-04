use rakia_core::constellation::{build_constellation, plan_from_changes};
use rakia_core::generated_types::Kind;
use rakia_core::manifest::BuildManifest;
use std::path::PathBuf;

fn elohim_app_manifest() -> (PathBuf, BuildManifest) {
    let json = r#"{
        "manifestVersion": "1.0",
        "pipeline": "elohim",
        "description": "Angular app",
        "steps": {
            "build-angular": {
                "description": "Build Angular",
                "inputs": { "sources": ["app/elohim-app/src/**"], "buildProcess": [] },
                "outputs": { "artifacts": ["elohim-app-dist"], "verify": null },
                "depends": ["elohim-sophia:build-sophia-umd"],
                "executor": {}
            },
            "build-site-image": {
                "description": "Build image",
                "inputs": { "sources": ["app/elohim-app/images/**"], "buildProcess": [] },
                "outputs": { "artifacts": ["site-image"], "verify": null },
                "depends": ["build-angular"],
                "executor": {}
            }
        }
    }"#;
    (
        PathBuf::from("app/elohim-app/build-manifest.json"),
        serde_json::from_str(json).unwrap(),
    )
}

fn sophia_manifest() -> (PathBuf, BuildManifest) {
    let json = r#"{
        "manifestVersion": "1.0",
        "pipeline": "elohim-sophia",
        "description": "Sophia UMD",
        "steps": {
            "build-sophia-umd": {
                "description": "Build sophia UMD bundle",
                "inputs": { "sources": ["sophia/packages/**"], "buildProcess": [] },
                "outputs": { "artifacts": ["sophia-umd"], "verify": null },
                "depends": [],
                "executor": {}
            }
        }
    }"#;
    (
        PathBuf::from("sophia/build-manifest.json"),
        serde_json::from_str(json).unwrap(),
    )
}

#[test]
fn build_constellation_resolves_cross_manifest_deps() {
    let manifests = vec![elohim_app_manifest(), sophia_manifest()];
    let constellation = build_constellation(&manifests).unwrap();

    assert_eq!(constellation.steps.len(), 3);

    let build_angular = constellation.get_step("elohim:build-angular").unwrap();
    assert!(build_angular
        .resolved_depends
        .contains(&"elohim-sophia:build-sophia-umd".to_string()));
}

#[test]
fn plan_from_changes_transitive_dependency() {
    let manifests = vec![elohim_app_manifest(), sophia_manifest()];
    let constellation = build_constellation(&manifests).unwrap();

    let changed = vec!["sophia/packages/core/src/index.ts".to_string()];
    let plan = plan_from_changes(&constellation, &changed).unwrap();

    let all_steps: Vec<&str> = plan
        .levels
        .iter()
        .flat_map(|level| level.iter().map(|(s, _)| s.qualified_name.as_str()))
        .collect();

    assert!(all_steps.contains(&"elohim-sophia:build-sophia-umd"));
    assert!(all_steps.contains(&"elohim:build-angular"));
    assert!(all_steps.contains(&"elohim:build-site-image"));
}

#[test]
fn plan_from_changes_no_match_produces_empty() {
    let manifests = vec![elohim_app_manifest(), sophia_manifest()];
    let constellation = build_constellation(&manifests).unwrap();

    let changed = vec!["unrelated/file.txt".to_string()];
    let plan = plan_from_changes(&constellation, &changed).unwrap();

    assert!(plan.levels.is_empty());
}

#[test]
fn plan_levels_are_topologically_ordered() {
    let manifests = vec![elohim_app_manifest(), sophia_manifest()];
    let constellation = build_constellation(&manifests).unwrap();

    let changed = vec!["sophia/packages/core/src/index.ts".to_string()];
    let plan = plan_from_changes(&constellation, &changed).unwrap();

    assert!(plan.levels.len() >= 2);
    assert!(plan.levels[0]
        .iter()
        .any(|(s, _)| s.qualified_name == "elohim-sophia:build-sophia-umd"));
}

#[test]
fn constellation_detects_cycle() {
    let json = r#"{
        "manifestVersion": "1.0",
        "pipeline": "cycle",
        "description": "cycle",
        "steps": {
            "a": {
                "description": "a",
                "inputs": { "sources": ["a/**"], "buildProcess": [] },
                "outputs": { "artifacts": [], "verify": null },
                "depends": ["b"],
                "executor": {}
            },
            "b": {
                "description": "b",
                "inputs": { "sources": ["b/**"], "buildProcess": [] },
                "outputs": { "artifacts": [], "verify": null },
                "depends": ["a"],
                "executor": {}
            }
        }
    }"#;
    let manifests = vec![(
        PathBuf::from("cycle/build-manifest.json"),
        serde_json::from_str(json).unwrap(),
    )];

    let result = build_constellation(&manifests);
    assert!(result.is_err());
}

#[test]
fn unresolved_dependency_fails() {
    let json = r#"{
        "manifestVersion": "1.0",
        "pipeline": "pipe",
        "description": "test",
        "steps": {
            "a": {
                "description": "a",
                "inputs": { "sources": [], "buildProcess": [] },
                "outputs": { "artifacts": [], "verify": null },
                "depends": ["nonexistent:step"],
                "executor": {}
            }
        }
    }"#;
    let manifests = vec![(
        PathBuf::from("p/build-manifest.json"),
        serde_json::from_str(json).unwrap(),
    )];

    let result = build_constellation(&manifests);
    assert!(result.is_err());
}

#[test]
fn build_process_path_match_affects_step() {
    let json = r#"{
        "manifestVersion": "1.0",
        "pipeline": "test",
        "description": "test",
        "steps": {
            "build": {
                "description": "Build",
                "inputs": { "sources": ["src/**/*.ts"], "buildProcess": ["package.json", "tsconfig.json"] },
                "outputs": { "artifacts": [], "verify": null },
                "depends": [],
                "executor": {}
            }
        }
    }"#;
    let manifests = vec![(
        PathBuf::from("test/build-manifest.json"),
        serde_json::from_str(json).unwrap(),
    )];

    let constellation = build_constellation(&manifests).expect("build constellation");

    // Changing package.json (a buildProcess input) should affect the step
    let plan = plan_from_changes(&constellation, &["package.json".to_string()]).expect("plan");
    assert!(
        !plan.is_empty(),
        "package.json change should affect step via buildProcess"
    );
    assert_eq!(plan.total_steps(), 1, "exactly one step should be affected");

    // Also verify that changing tsconfig.json works
    let plan2 = plan_from_changes(&constellation, &["tsconfig.json".to_string()]).expect("plan");
    assert!(
        !plan2.is_empty(),
        "tsconfig.json change should affect step via buildProcess"
    );

    // And that unrelated files don't match
    let plan3 = plan_from_changes(&constellation, &["unrelated.txt".to_string()]).expect("plan");
    assert!(plan3.is_empty(), "unrelated file should not affect step");
}

#[test]
fn duplicate_dependency_still_plans_dependent() {
    let json = r#"{
        "manifestVersion": "1.0",
        "pipeline": "duplicate",
        "description": "duplicate dependency",
        "steps": {
            "upstream": {
                "description": "Upstream",
                "inputs": { "sources": ["src/upstream/**"], "buildProcess": [] },
                "outputs": { "artifacts": [], "verify": null },
                "depends": [],
                "executor": {}
            },
            "dependent": {
                "description": "Dependent",
                "inputs": { "sources": ["src/dependent/**"], "buildProcess": [] },
                "outputs": { "artifacts": [], "verify": null },
                "depends": ["upstream", "upstream"],
                "executor": {}
            }
        }
    }"#;
    let manifests = vec![(
        PathBuf::from("duplicate/build-manifest.json"),
        serde_json::from_str(json).unwrap(),
    )];
    let mut constellation = build_constellation(&manifests).unwrap();

    let dependent = constellation.get_step("duplicate:dependent").unwrap();
    assert_eq!(dependent.resolved_depends, vec!["duplicate:upstream".to_string()]);
    constellation
        .steps
        .get_mut("duplicate:dependent")
        .unwrap()
        .resolved_depends
        .push("duplicate:upstream".to_string());

    let plan = plan_from_changes(&constellation, &["src/upstream/lib.rs".to_string()]).unwrap();
    let (_, reasons) = plan
        .levels
        .iter()
        .flatten()
        .find(|(step, _)| step.qualified_name == "duplicate:dependent")
        .expect("dependent is planned");
    assert!(reasons.iter().any(|reason| {
        reason.kind == Kind::UpstreamNode && reason.upstream.as_deref() == Some("duplicate:upstream")
    }));
}

#[test]
fn identical_manifest_copies_still_plan_dependent() {
    let original = elohim_app_manifest();
    let duplicate = (
        PathBuf::from(".worktrees/copy/app/elohim-app/build-manifest.json"),
        original.1.clone(),
    );
    let manifests = vec![original, duplicate, sophia_manifest()];
    let constellation = build_constellation(&manifests).unwrap();

    let build_angular = constellation.get_step("elohim:build-angular").unwrap();
    assert_eq!(
        build_angular.resolved_depends,
        vec!["elohim-sophia:build-sophia-umd".to_string()]
    );

    let changed = vec!["sophia/packages/core/src/index.ts".to_string()];
    let plan = plan_from_changes(&constellation, &changed).unwrap();
    assert_eq!(plan.total_steps(), 3);
    let (_, reasons) = plan
        .levels
        .iter()
        .flatten()
        .find(|(step, _)| step.qualified_name == "elohim:build-angular")
        .expect("dependent is planned");
    assert!(reasons.iter().any(|reason| {
        reason.kind == Kind::UpstreamNode && reason.upstream.as_deref() == Some("elohim-sophia:build-sophia-umd")
    }));

    let (_, reasons) = plan
        .levels
        .iter()
        .flatten()
        .find(|(step, _)| step.qualified_name == "elohim:build-site-image")
        .expect("same-manifest dependent is planned");
    assert!(reasons.iter().any(|reason| {
        reason.kind == Kind::UpstreamNode && reason.upstream.as_deref() == Some("elohim:build-angular")
    }));
}
