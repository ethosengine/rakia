use rakia_core::constellation::{build_constellation, plan_from_changes, plan_from_changes_classified, TopoPlan};
use rakia_core::generated_types::{AffectedReason, InputClass, Kind};
use rakia_core::inputs::InputSelection;
use rakia_core::manifest::BuildManifest;
use serde_json::{json, Value};
use std::path::PathBuf;

fn step(sources: &[&str], build_process: &[&str], depends: &[&str]) -> Value {
    json!({
        "description": "fixture step",
        "inputs": {
            "sources": sources,
            "buildProcess": build_process,
        },
        "outputs": { "artifacts": [], "verify": null },
        "depends": depends,
        "executor": {},
    })
}

fn manifest(pipeline: &str, steps: Value) -> (PathBuf, BuildManifest) {
    let value = json!({
        "manifestVersion": "1.0",
        "pipeline": pipeline,
        "description": "input class fixture",
        "steps": steps,
    });
    (
        PathBuf::from(format!("{pipeline}/build-manifest.json")),
        serde_json::from_value(value).expect("parse fixture manifest"),
    )
}

fn reasons_for<'a>(plan: &'a TopoPlan, qualified_name: &str) -> Option<&'a [AffectedReason]> {
    plan.levels
        .iter()
        .flatten()
        .find(|(step, _)| step.qualified_name == qualified_name)
        .map(|(_, reasons)| reasons.as_slice())
}

#[test]
fn pipeline_only_change_is_build_process_in_all_and_absent_from_sources() {
    let manifests = vec![manifest(
        "pipeline-only",
        json!({
            "build": step(&["src/**"], &["Jenkinsfile@buildApp"], &[]),
        }),
    )];
    let constellation = build_constellation(&manifests).expect("build constellation");
    let changed = vec!["Jenkinsfile".to_string()];

    let all = plan_from_changes_classified(&constellation, &changed, InputSelection::All).expect("plan all inputs");
    let reasons = reasons_for(&all, "pipeline-only:build").expect("build is selected");
    assert_eq!(reasons.len(), 1);
    assert_eq!(reasons[0].kind, Kind::ChangedFile);
    assert_eq!(reasons[0].input_class, Some(InputClass::BuildProcess));
    assert_eq!(reasons[0].path.as_deref(), Some("Jenkinsfile"));

    let sources =
        plan_from_changes_classified(&constellation, &changed, InputSelection::Sources).expect("plan source inputs");
    assert!(sources.is_empty());
}

#[test]
fn source_only_change_is_sources_under_both_selections() {
    let manifests = vec![manifest(
        "source-only",
        json!({
            "build": step(&["src/**"], &["Jenkinsfile"], &[]),
        }),
    )];
    let constellation = build_constellation(&manifests).expect("build constellation");
    let changed = vec!["src/lib.rs".to_string()];

    for selection in [InputSelection::All, InputSelection::Sources] {
        let plan = plan_from_changes_classified(&constellation, &changed, selection).expect("plan classified inputs");
        let reasons = reasons_for(&plan, "source-only:build").expect("build is selected");
        assert_eq!(reasons.len(), 1);
        assert_eq!(reasons[0].input_class, Some(InputClass::Sources));
        assert_eq!(reasons[0].path.as_deref(), Some("src/lib.rs"));
    }
}

#[test]
fn shared_path_is_classified_per_step() {
    let manifests = vec![
        manifest(
            "p1",
            json!({
                "source-user": step(&["shared/**"], &[], &[]),
            }),
        ),
        manifest(
            "p2",
            json!({
                "pipeline-user": step(&["p2/src/**"], &["shared/pipeline.yml@run"], &[]),
            }),
        ),
    ];
    let constellation = build_constellation(&manifests).expect("build constellation");
    let changed = vec!["shared/pipeline.yml".to_string()];

    let all = plan_from_changes_classified(&constellation, &changed, InputSelection::All).expect("plan all inputs");
    assert_eq!(
        reasons_for(&all, "p1:source-user").expect("source user is selected")[0].input_class,
        Some(InputClass::Sources)
    );
    assert_eq!(
        reasons_for(&all, "p2:pipeline-user").expect("pipeline user is selected")[0].input_class,
        Some(InputClass::BuildProcess)
    );

    let sources =
        plan_from_changes_classified(&constellation, &changed, InputSelection::Sources).expect("plan source inputs");
    assert!(reasons_for(&sources, "p1:source-user").is_some());
    assert!(reasons_for(&sources, "p2:pipeline-user").is_none());
}

#[test]
fn own_pipeline_file_is_subtracted_from_broad_sources() {
    let manifests = vec![manifest(
        "eprfs-shape",
        json!({
            "build": step(&["x/**"], &["x/Jenkinsfile"], &[]),
        }),
    )];
    let constellation = build_constellation(&manifests).expect("build constellation");
    let pipeline_change = vec!["x/Jenkinsfile".to_string()];

    let all =
        plan_from_changes_classified(&constellation, &pipeline_change, InputSelection::All).expect("plan all inputs");
    let reasons = reasons_for(&all, "eprfs-shape:build").expect("build is selected");
    assert_eq!(reasons.len(), 1);
    assert_eq!(reasons[0].input_class, Some(InputClass::BuildProcess));

    let sources = plan_from_changes_classified(&constellation, &pipeline_change, InputSelection::Sources)
        .expect("plan source inputs");
    assert!(sources.is_empty());

    let source_change = vec!["x/src/a.rs".to_string()];
    let source_plan = plan_from_changes_classified(&constellation, &source_change, InputSelection::Sources)
        .expect("plan source inputs");
    assert_eq!(
        reasons_for(&source_plan, "eprfs-shape:build").expect("build is selected")[0].input_class,
        Some(InputClass::Sources)
    );
}

#[test]
fn build_process_selection_propagates_only_under_all() {
    let manifests = vec![manifest(
        "upstream",
        json!({
            "a": step(&["a/src/**"], &["a/Jenkinsfile"], &[]),
            "b": step(&["b/src/**"], &[], &["a"]),
        }),
    )];
    let constellation = build_constellation(&manifests).expect("build constellation");
    let changed = vec!["a/Jenkinsfile".to_string()];

    let all = plan_from_changes_classified(&constellation, &changed, InputSelection::All).expect("plan all inputs");
    assert_eq!(
        reasons_for(&all, "upstream:a").expect("a is selected")[0].input_class,
        Some(InputClass::BuildProcess)
    );
    let b_reasons = reasons_for(&all, "upstream:b").expect("b is selected");
    assert_eq!(b_reasons.len(), 1);
    assert_eq!(b_reasons[0].kind, Kind::UpstreamNode);
    assert_eq!(b_reasons[0].input_class, Some(InputClass::Upstream));
    assert_eq!(b_reasons[0].upstream.as_deref(), Some("upstream:a"));

    let sources =
        plan_from_changes_classified(&constellation, &changed, InputSelection::Sources).expect("plan source inputs");
    assert!(sources.is_empty());
}

#[test]
fn legacy_plan_serialization_remains_byte_compatible() {
    let manifests = vec![manifest(
        "legacy",
        json!({
            "a": step(&["src/a.rs"], &[], &[]),
            "b": step(&["src/b.rs"], &[], &["a"]),
        }),
    )];
    let constellation = build_constellation(&manifests).expect("build constellation");
    let plan = plan_from_changes(&constellation, &["src/a.rs".to_string()]).expect("plan legacy inputs");
    let output: Vec<Vec<(&str, &[AffectedReason])>> = plan
        .levels
        .iter()
        .map(|level| {
            level
                .iter()
                .map(|(step, reasons)| (step.qualified_name.as_str(), reasons.as_slice()))
                .collect()
        })
        .collect();

    assert_eq!(
        serde_json::to_string(&output).expect("serialize legacy plan output"),
        r#"[[["legacy:a",[{"kind":"changedFile","path":"src/a.rs"}]]],[["legacy:b",[{"kind":"upstreamNode","upstream":"legacy:a"}]]]]"#
    );
}

#[test]
fn direct_reasons_precede_upstream_reasons() {
    let manifests = vec![manifest(
        "mixed",
        json!({
            "a": step(&["src/a.rs"], &[], &[]),
            "b": step(&["src/b.rs"], &[], &["a"]),
        }),
    )];
    let constellation = build_constellation(&manifests).expect("build constellation");
    let changed = vec!["src/a.rs".to_string(), "src/b.rs".to_string()];

    let plan = plan_from_changes_classified(&constellation, &changed, InputSelection::All).expect("plan all inputs");
    let reasons = reasons_for(&plan, "mixed:b").expect("b is selected");
    assert_eq!(reasons.len(), 2);
    assert_eq!(reasons[0].kind, Kind::ChangedFile);
    assert_eq!(reasons[0].input_class, Some(InputClass::Sources));
    assert_eq!(reasons[1].kind, Kind::UpstreamNode);
    assert_eq!(reasons[1].input_class, Some(InputClass::Upstream));
    assert_eq!(reasons[1].upstream.as_deref(), Some("mixed:a"));
}

#[test]
fn affected_reason_input_class_round_trips_and_none_is_omitted() {
    let legacy = AffectedReason {
        kind: Kind::ChangedFile,
        input_class: None,
        path: Some("src/lib.rs".to_string()),
        upstream: None,
    };
    let legacy_json = serde_json::to_string(&legacy).expect("serialize legacy reason");
    assert_eq!(legacy_json, r#"{"kind":"changedFile","path":"src/lib.rs"}"#);
    assert_eq!(
        serde_json::from_str::<AffectedReason>(&legacy_json).expect("deserialize legacy reason"),
        legacy
    );

    let classified = AffectedReason {
        kind: Kind::ChangedFile,
        input_class: Some(InputClass::BuildProcess),
        path: Some("Jenkinsfile".to_string()),
        upstream: None,
    };
    let classified_json = serde_json::to_string(&classified).expect("serialize classified reason");
    assert_eq!(
        classified_json,
        r#"{"kind":"changedFile","inputClass":"buildProcess","path":"Jenkinsfile"}"#
    );
    assert_eq!(
        serde_json::from_str::<AffectedReason>(&classified_json).expect("deserialize classified reason"),
        classified
    );
}
