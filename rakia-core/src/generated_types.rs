//! AUTO-GENERATED from elohim/rakia/schemas/v1/.
//! DO NOT EDIT — regenerate with: pnpm run rakia:codegen:rs
//!
//! Source schemas:
//!   - build-manifest.schema.json
//!   - build-plan.schema.json

#![allow(missing_docs)]

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

// ======================================================================

// From: build-manifest.schema.json

// ======================================================================

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub description: String,
    pub inputs: StepInputs,
    pub outputs: StepOutputs,
    /// Step dependencies — bare name for same-manifest, 'pipeline:step' for cross-manifest
    pub depends: Vec<String>,
    pub executor: BuildExecutor,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepInputs {
    /// Glob patterns for source files (relative to repo root)
    pub sources: Vec<String>,
    /// References to build logic — 'File@functionName' for function hash, 'File' for whole-file hash
    pub build_process: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepOutputs {
    /// Named output artifacts this step produces
    pub artifacts: Vec<String>,
    /// Shell command to confirm artifact was produced
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verify: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildExecutor {
    /// Discriminator for rakia-native execution dispatch. Known values today: shell, rustCargo, pnpm, noOp. Extensible — future kinds (experienceStory, containerImage, composition) are added without a schema-version bump. Peers MUST tolerate unknown kinds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Set when kind=shell. The full shell command to run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// Set when kind=pnpm or kind=rustCargo. Package name within the workspace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    /// Set when kind=pnpm. The package.json script name to invoke.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script: Option<String>,
    /// Set when kind=rustCargo. Cargo workspace member crate name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_member: Option<String>,
    /// Optional CLI arguments appended to the executor invocation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<String>>,
    /// Jenkins stage name — legacy Jenkins dispatch binding. Present in all current manifests; will be optional once rakia-executor replaces Jenkins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<String>,
    /// Jenkinsfile helper function name — legacy Jenkins dispatch binding. Null if the stage is implemented inline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeploymentConfig {
    /// Map of environment name (e.g. alpha, staging) to deployment target config
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub targets: Option<BTreeMap<String, DeploymentTarget>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeploymentTarget {
    /// URL polled after deployment to confirm the target is healthy
    pub health_check: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GateConfig {
    /// Map of logical gate-project name to gate config. Keys are arbitrary identifiers used by the orchestrator.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projects: Option<BTreeMap<String, GateProject>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GateProject {
    /// Repo-root-relative working directory scanned for changes
    pub dir: String,
    /// Step IDs in this manifest that this gate project is responsible for. Omit to associate with all steps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildManifest {
    /// Schema version for the manifest format
    pub manifest_version: String,
    /// Pipeline name — must match orchestrator's pipeline identifier
    pub pipeline: String,
    /// Human-readable description of this pipeline's purpose
    pub description: String,
    /// If true, pipeline is never auto-triggered by the orchestrator
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manual_only: Option<bool>,
    /// Map of step name to step definition
    pub steps: BTreeMap<String, Step>,
    /// Deployment target configuration. Omit or leave empty for pipelines with no deployment step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deployment: Option<DeploymentConfig>,
    /// Changeset-gate configuration. Maps logical project names to the directories and steps rakia monitors for change detection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gate: Option<GateConfig>,
}

// ======================================================================

// From: build-plan.schema.json

// ======================================================================

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Baseline {
    /// Git ref name, e.g. refs/notes/rakia/baselines/elohim
    pub r#ref: String,
    /// Baseline commit SHA-1 (40-char hex)
    pub commit: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Head {
    pub commit: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolInfo {
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedStep {
    pub pipeline: String,
    pub name: String,
    /// pipeline:name
    pub qualified_name: String,
    /// BritCid hex — content-addressed hash of step inputs
    pub fingerprint: String,
    pub depends: Vec<String>,
    pub affected_by: Vec<AffectedReason>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AffectedReason {
    pub kind: Kind,
    /// Set when kind=changedFile
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Set when kind=upstreamNode (qualified step name of the upstream)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upstream: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildPlan {
    /// Schema version. Bumps when the BuildPlan shape changes.
    pub plan_version: String,
    /// Git baseline reference point for change detection
    pub baseline: Baseline,
    /// Current HEAD commit
    pub head: Head,
    /// Workspace-relative paths that differ between baseline and head. Empty when --files was used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed_paths: Option<Vec<String>>,
    /// Topologically grouped — level 0 has no deps within the plan, level 1 depends only on level 0, etc.
    pub levels: Vec<Vec<PlannedStep>>,
    /// RFC 3339 timestamp
    pub generated_at: String,
    /// Tool that generated this plan
    pub tool: ToolInfo,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    #[serde(rename = "changedFile")]
    ChangedFile,
    #[serde(rename = "upstreamNode")]
    UpstreamNode,
    #[serde(rename = "inputFingerprint")]
    InputFingerprint,
    #[serde(rename = "alwaysAffected")]
    AlwaysAffected,
}
