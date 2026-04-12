//! Build manifest types — the constellations that hang in the firmament.
//!
//! Reads the existing `build-manifest.json` format from the Elohim monorepo.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A build manifest — declares what a project builds, its inputs, outputs,
/// and dependencies on other build steps.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildManifest {
    pub manifest_version: String,
    pub pipeline: String,
    pub description: String,
    pub steps: BTreeMap<String, BuildStep>,
    #[serde(default)]
    pub gate: serde_json::Value,
    #[serde(default)]
    pub deployment: serde_json::Value,
}

/// A single build step within a manifest.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildStep {
    pub description: String,
    pub inputs: BuildInputs,
    pub outputs: BuildOutputs,
    #[serde(default)]
    pub depends: Vec<String>,
    #[serde(default)]
    pub executor: serde_json::Value,
}

/// Declared inputs for a build step — source globs and build process files.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildInputs {
    pub sources: Vec<String>,
    #[serde(default)]
    pub build_process: Vec<String>,
}

/// Declared outputs for a build step.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildOutputs {
    pub artifacts: Vec<String>,
    pub verify: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_existing_manifest_format() {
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
                    "depends": []
                }
            },
            "gate": {},
            "deployment": {}
        }"#;

        let manifest: BuildManifest = serde_json::from_str(json).unwrap();
        assert_eq!(manifest.pipeline, "elohim-orchestrator");
        assert_eq!(manifest.steps.len(), 1);
        assert!(manifest.steps.contains_key("lint"));
    }
}
