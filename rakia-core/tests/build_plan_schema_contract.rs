//! Validates that BuildPlan serialization conforms to build-plan.schema.json.
//! Catches drift between Rust struct changes (via codegen) and the schema contract.

use rakia_core::build_plan::to_build_plan;
use rakia_core::constellation::{QualifiedStep, TopoPlan};
use rakia_core::generated_types::{AffectedReason, Kind};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

fn load_schema() -> Value {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let path = manifest_dir.join("../schemas/v1/build-plan.schema.json");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {path:?}: {e}"));
    serde_json::from_str(&text).expect("parse schema")
}

fn validate(instance: &Value, schema: &Value) {
    let validator = jsonschema::draft202012::new(schema).expect("compile schema");
    let errors: Vec<String> = validator
        .iter_errors(instance)
        .map(|e| format!("{}: {e}", e.instance_path))
        .collect();
    if !errors.is_empty() {
        panic!("BuildPlan failed schema validation:\n{}", errors.join("\n"));
    }
}

#[test]
fn empty_plan_validates() {
    let schema = load_schema();
    let plan = TopoPlan { levels: vec![] };
    let bp = to_build_plan(
        &plan,
        "refs/notes/rakia/baselines/test",
        &"a".repeat(40),
        &"b".repeat(40),
        &[],
        "0.0.0",
        &BTreeMap::new(),
    );
    let json = serde_json::to_value(&bp).expect("serialize");
    validate(&json, &schema);
}

#[test]
fn populated_plan_validates() {
    let schema = load_schema();
    let step = QualifiedStep {
        qualified_name: "elohim-app:build".to_string(),
        pipeline: "elohim-app".to_string(),
        step_name: "build".to_string(),
        description: "Build Angular".to_string(),
        source_patterns: vec!["src/**/*.ts".to_string()],
        build_process: vec![],
        artifacts: vec!["dist/".to_string()],
        resolved_depends: vec![],
        manifest_path: PathBuf::new(),
    };
    let reason = AffectedReason {
        kind: Kind::ChangedFile,
        input_class: None,
        path: Some("src/foo.ts".to_string()),
        upstream: None,
    };
    let plan = TopoPlan {
        levels: vec![vec![(step, vec![reason])]],
    };
    let bp = to_build_plan(
        &plan,
        "refs/notes/rakia/baselines/elohim-app",
        &"a".repeat(40),
        &"b".repeat(40),
        &["src/foo.ts".to_string()],
        "0.1.0",
        &BTreeMap::new(),
    );
    let json = serde_json::to_value(&bp).expect("serialize");
    validate(&json, &schema);
}
