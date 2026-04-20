//! BuildPlan output contract — converter from internal TopoPlan to schema-defined
//! BuildPlan.
//!
//! Internal `TopoPlan` (in constellation.rs) is engine-side and may evolve.
//! `BuildPlan` (generated from build-plan.schema.json) is the wire contract
//! that `brit plan` returns and that future P2P dispatch will gossip.

use crate::constellation::{QualifiedStep, TopoPlan};
use crate::generated_types::{Baseline, BuildPlan, Head, PlannedStep, ToolInfo};

/// Convert an internal TopoPlan + change-detection context into the
/// schema-conforming BuildPlan.
///
/// `baseline_ref` — git ref name (e.g. "refs/notes/rakia/baselines/elohim")
/// `baseline_commit` — 40-char hex SHA
/// `head_commit` — 40-char hex SHA
/// `changed_paths` — workspace-relative paths (empty when --files was used)
/// `tool_version` — version string of the brit binary
pub fn to_build_plan(
    plan: &TopoPlan,
    baseline_ref: &str,
    baseline_commit: &str,
    head_commit: &str,
    changed_paths: &[String],
    tool_version: &str,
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
                    fingerprint: compute_fingerprint(step),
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
        head: Head { commit: head_commit.to_string() },
        changed_paths: Some(changed_paths.to_vec()),
        levels,
        generated_at: chrono::Utc::now().to_rfc3339(),
        tool: ToolInfo {
            name: "brit".to_string(),
            version: tool_version.to_string(),
        },
    }
}

/// Placeholder fingerprint — Stage 2 will use brit-graph's ContentFingerprint
/// for content-addressed plan dispatch. For now, a deterministic hex string
/// over qualified name + source patterns + build_process patterns.
fn compute_fingerprint(step: &QualifiedStep) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    step.qualified_name.hash(&mut hasher);
    step.source_patterns.hash(&mut hasher);
    step.build_process.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constellation::TopoPlan;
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
        let bp = to_build_plan(
            &plan,
            "refs/x",
            &"0".repeat(40),
            &"1".repeat(40),
            &[],
            "0.0.0",
        );
        assert_eq!(bp.plan_version, "1.0");
        assert!(bp.levels.is_empty());
    }

    #[test]
    fn single_step_with_changed_file_reason() {
        let step = sample_step("build");
        let reason = AffectedReason {
            kind: Kind::ChangedFile,
            path: Some("src/foo.ts".to_string()),
            upstream: None,
        };
        let plan = TopoPlan {
            levels: vec![vec![(step, vec![reason])]],
        };
        let bp = to_build_plan(
            &plan,
            "refs/notes/rakia/baselines/p",
            &"a".repeat(40),
            &"b".repeat(40),
            &["src/foo.ts".to_string()],
            "0.1.0",
        );
        assert_eq!(bp.levels.len(), 1);
        assert_eq!(bp.levels[0].len(), 1);
        assert_eq!(bp.levels[0][0].qualified_name, "p:build");
        assert_eq!(bp.levels[0][0].affected_by.len(), 1);
        assert_eq!(bp.levels[0][0].affected_by[0].path.as_deref(), Some("src/foo.ts"));
    }
}
