//! Baseline ref management — read/write pipeline baselines as git refs.
//!
//! Baselines live at `refs/notes/rakia/baselines/{pipeline}`.
//! They survive executor death because they're git refs, not artifacts.

use std::path::Path;

/// Errors from baseline operations.
#[derive(Debug, thiserror::Error)]
pub enum BaselineError {
    /// Failed to open repository.
    #[error("failed to open repository: {0}")]
    OpenRepo(String),
    /// Ref operation failed.
    #[error("ref error: {0}")]
    Ref(String),
    /// JSON parse error.
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    /// IO error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

const BASELINE_PREFIX: &str = "refs/notes/rakia/baselines/";

/// Read the baseline commit for a pipeline.
/// Returns `None` if no baseline has been set.
pub fn read_baseline(repo_path: &Path, pipeline: &str) -> Result<Option<String>, BaselineError> {
    let repo = gix::open(repo_path).map_err(|e| BaselineError::OpenRepo(e.to_string()))?;
    let ref_name = format!("{BASELINE_PREFIX}{pipeline}");

    let reference = repo
        .try_find_reference(ref_name.as_str())
        .map_err(|e| BaselineError::Ref(e.to_string()))?;
    reference
        .map(|reference| {
            reference
                .try_id()
                .map(|id| id.to_string())
                .ok_or_else(|| BaselineError::Ref(format!("{ref_name} is symbolic")))
        })
        .transpose()
}

/// Write a baseline commit for a pipeline.
///
/// Overwrites any previously stored baseline for that pipeline.
pub fn write_baseline(repo_path: &Path, pipeline: &str, commit_sha: &str) -> Result<(), BaselineError> {
    let repo = gix::open(repo_path).map_err(|e| BaselineError::OpenRepo(e.to_string()))?;
    let ref_name = format!("{BASELINE_PREFIX}{pipeline}");

    let id = repo
        .rev_parse_single(commit_sha)
        .map_err(|e| BaselineError::Ref(e.to_string()))?
        .detach();

    repo.reference(
        ref_name.as_str(),
        id,
        gix::refs::transaction::PreviousValue::Any,
        format!("rakia: set baseline for {pipeline}"),
    )
    .map_err(|e| BaselineError::Ref(e.to_string()))?;

    Ok(())
}

/// Migrate baselines from a Jenkins `pipeline-baselines.json` file.
///
/// Expected format:
/// ```json
/// { "pipelines": { "name": { "lastSuccessfulCommit": "sha" } } }
/// ```
///
/// Returns the list of pipeline names that were successfully migrated.
pub fn migrate_baselines(repo_path: &Path, json_path: &Path) -> Result<Vec<String>, BaselineError> {
    let content = std::fs::read_to_string(json_path)?;
    let data: serde_json::Value = serde_json::from_str(&content)?;

    let mut migrated = Vec::new();

    if let Some(pipelines) = data.get("pipelines").and_then(|v| v.as_object()) {
        for (name, info) in pipelines {
            if let Some(commit) = info.get("lastSuccessfulCommit").and_then(|v| v.as_str()) {
                write_baseline(repo_path, name, commit)?;
                migrated.push(name.clone());
            }
        }
    }

    migrated.sort();
    Ok(migrated)
}
