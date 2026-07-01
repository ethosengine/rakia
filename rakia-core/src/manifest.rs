//! Build manifest types — the constellations that hang in the firmament.
//!
//! Reads the existing `build-manifest.json` format from the Elohim monorepo.
//! Types are generated from `elohim/rakia/schemas/v1/build-manifest.schema.json`
//! (see `generated_types`). Hand-writing types that mirror the schema is
//! forbidden — drift between schema and code is the IoC enforcement boundary.

pub use crate::generated_types::{
    BuildExecutor, BuildManifest, DeploymentConfig as BuildDeployment, DeploymentTarget, GateConfig as BuildGate,
    GateProject, Step as BuildStep, StepInputs as BuildInputs, StepOutputs as BuildOutputs,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_minimal_manifest() {
        let json = r#"{
            "manifestVersion": "1.0",
            "pipeline": "elohim-orchestrator",
            "description": "CI orchestrator",
            "steps": {
                "lint": {
                    "description": "Lint Jenkinsfiles",
                    "inputs": {
                        "sources": ["**/Jenkinsfile*"],
                        "buildProcess": []
                    },
                    "outputs": {
                        "artifacts": [],
                        "verify": null
                    },
                    "depends": [],
                    "executor": { "stage": "lint", "function": null }
                }
            }
        }"#;

        let m: BuildManifest = serde_json::from_str(json).expect("parse");
        assert_eq!(m.pipeline, "elohim-orchestrator");
        assert_eq!(m.steps.len(), 1);
        let lint = m.steps.get("lint").expect("lint exists");
        assert_eq!(lint.inputs.sources, vec!["**/Jenkinsfile*"]);
        assert_eq!(lint.depends.len(), 0);
        // Executor present, with stage="lint" and function=None
        assert_eq!(lint.executor.stage.as_deref(), Some("lint"));
        assert!(lint.executor.function.is_none());
    }

    #[test]
    fn parse_real_manifest_app_elohim_app() {
        // Sanity: a real manifest from the monorepo parses cleanly through generated types.
        // The target path is monorepo-relative, so this only runs when rakia is checked out
        // inside the elohim monorepo. In a standalone checkout (e.g. rakia's own CI) the file
        // is absent, so the check is skipped rather than failed — hermetic parsing coverage
        // lives in the inline-JSON test above.
        // CARGO_MANIFEST_DIR = <repo-root>/elohim/rakia/rakia-core
        // target path  = <repo-root>/app/elohim-app/build-manifest.json
        let path =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../app/elohim-app/build-manifest.json");
        if !path.exists() {
            eprintln!("skipping parse_real_manifest_app_elohim_app: {path:?} not present (standalone checkout)");
            return;
        }
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {path:?}: {e}"));
        let m: BuildManifest = serde_json::from_str(&text).unwrap_or_else(|e| panic!("parse: {e}"));
        assert_eq!(m.pipeline, "elohim");
        assert!(!m.steps.is_empty());
    }
}
