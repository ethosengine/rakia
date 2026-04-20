//! BuildPlan output contract — converter from internal TopoPlan to schema-defined
//! BuildPlan.
//!
//! Internal `TopoPlan` (in constellation.rs) is engine-side and may evolve.
//! `BuildPlan` (generated from build-plan.schema.json) is the wire contract
//! that `brit plan` returns and that future P2P dispatch will gossip.
//!
//! This module is IO-free. Content-addressed fingerprints are computed by
//! callers that have access to a git repo handle (see brit-cli's plan
//! subcommand) and passed in via the `fingerprints` map. Tests and other
//! callers that don't have a repo can pass `&BTreeMap::new()`; missing
//! entries produce empty fingerprint strings.

use std::collections::BTreeMap;

use crate::constellation::TopoPlan;
use crate::generated_types::{Baseline, BuildPlan, Head, PlannedStep, ToolInfo};

/// Convert an internal TopoPlan + change-detection context into the
/// schema-conforming BuildPlan.
///
/// Parameters:
/// - `baseline_ref` — git ref name (e.g. "refs/notes/rakia/baselines/elohim")
/// - `baseline_commit` — 40-char hex SHA
/// - `head_commit` — 40-char hex SHA
/// - `changed_paths` — workspace-relative paths (empty when --files was used)
/// - `tool_version` — version string of the brit binary
/// - `fingerprints` — qualified_name → BritCid hex string. Missing entries
///   yield empty fingerprint strings (`""`). Callers that want
///   content-addressed fingerprints should populate this map via
///   `brit_graph::fingerprint::ContentFingerprint::from_repo_globs`.
pub fn to_build_plan(
    plan: &TopoPlan,
    baseline_ref: &str,
    baseline_commit: &str,
    head_commit: &str,
    changed_paths: &[String],
    tool_version: &str,
    fingerprints: &BTreeMap<String, String>,
) -> BuildPlan {
    let levels: Vec<Vec<PlannedStep>> = plan
        .levels
        .iter()
        .map(|level| {
            level
                .iter()
                .map(|(step, reasons)| PlannedStep {
                    pipeline: step.pipeline.clone(),
                    name: step.step_name.clone(),
                    qualified_name: step.qualified_name.clone(),
                    fingerprint: fingerprints
                        .get(&step.qualified_name)
                        .cloned()
                        .unwrap_or_default(),
                    depends: step.resolved_depends.clone(),
                    affected_by: reasons.clone(),
                })
                .collect()
        })
        .collect();

    BuildPlan {
        plan_version: "1.0".to_string(),
        baseline: Baseline {
            r#ref: baseline_ref.to_string(),
            commit: baseline_commit.to_string(),
        },
        head: Head {
            commit: head_commit.to_string(),
        },
        changed_paths: Some(changed_paths.to_vec()),
        levels,
        generated_at: chrono::Utc::now().to_rfc3339(),
        tool: ToolInfo {
            name: "brit".to_string(),
            version: tool_version.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constellation::QualifiedStep;
    use crate::generated_types::{AffectedReason, Kind};
    use std::path::PathBuf;

    fn sample_step(name: &str) -> QualifiedStep {
        QualifiedStep {
            qualified_name: format!("p:{name}"),
            pipeline: "p".to_string(),
            step_name: name.to_string(),
            description: String::new(),
            source_patterns: vec![],
            build_process: vec![],
            artifacts: vec![],
            resolved_depends: vec![],
            manifest_path: PathBuf::new(),
        }
    }

    #[test]
    fn empty_plan_produces_empty_levels() {
        let plan = TopoPlan { levels: vec![] };
        let fps = BTreeMap::new();
        let bp = to_build_plan(
            &plan,
            "refs/x",
            &"0".repeat(40),
            &"1".repeat(40),
            &[],
            "0.0.0",
            &fps,
        );
        assert_eq!(bp.plan_version, "1.0");
        assert!(bp.levels.is_empty());
    }

    #[test]
    fn fingerprint_from_map_is_propagated_into_planned_step() {
        let step = sample_step("build");
        let reason = AffectedReason {
            kind: Kind::ChangedFile,
            path: Some("src/foo.ts".to_string()),
            upstream: None,
        };
        let plan = TopoPlan {
            levels: vec![vec![(step, vec![reason])]],
        };
        let mut fps = BTreeMap::new();
        fps.insert("p:build".to_string(), "deadbeef".repeat(8));
        let bp = to_build_plan(
            &plan,
            "refs/x",
            &"a".repeat(40),
            &"b".repeat(40),
            &["src/foo.ts".to_string()],
            "0.0.0",
            &fps,
        );
        assert_eq!(bp.levels[0][0].fingerprint, "deadbeef".repeat(8));
    }

    #[test]
    fn missing_fingerprint_in_map_produces_empty_string() {
        let step = sample_step("build");
        let reason = AffectedReason {
            kind: Kind::ChangedFile,
            path: Some("src/foo.ts".to_string()),
            upstream: None,
        };
        let plan = TopoPlan {
            levels: vec![vec![(step, vec![reason])]],
        };
        let fps = BTreeMap::new(); // empty
        let bp = to_build_plan(
            &plan,
            "refs/x",
            &"a".repeat(40),
            &"b".repeat(40),
            &[],
            "0.0.0",
            &fps,
        );
        assert_eq!(bp.levels[0][0].fingerprint, "");
    }
}
