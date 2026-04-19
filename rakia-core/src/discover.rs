//! Manifest discovery — find all `build-manifest.json` files in a worktree.

use std::path::{Path, PathBuf};

use crate::manifest::BuildManifest;

/// Errors from manifest discovery.
#[derive(Debug, thiserror::Error)]
pub enum DiscoverError {
    /// Filesystem error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// JSON parse error.
    #[error("parse error in {path}: {source}")]
    Parse {
        /// Path to the manifest file.
        path: PathBuf,
        /// The parse error.
        source: serde_json::Error,
    },
}

/// Directories to skip during discovery.
const SKIP_DIRS: &[&str] = &["node_modules", ".git", "target", ".hc_live"];

/// Discover and parse all `build-manifest.json` files under `root`.
pub fn discover_manifests(root: &Path) -> Result<Vec<(PathBuf, BuildManifest)>, DiscoverError> {
    let mut results = Vec::new();
    walk_dir(root, &mut results)?;
    results.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(results)
}

fn walk_dir(
    dir: &Path,
    results: &mut Vec<(PathBuf, BuildManifest)>,
) -> Result<(), DiscoverError> {
    let entries = std::fs::read_dir(dir)?;
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if SKIP_DIRS.iter().any(|&skip| name_str == skip) {
                continue;
            }
            walk_dir(&path, results)?;
        } else if entry.file_name() == "build-manifest.json" {
            let content = std::fs::read_to_string(&path)?;
            let manifest: BuildManifest = serde_json::from_str(&content).map_err(|e| {
                DiscoverError::Parse {
                    path: path.clone(),
                    source: e,
                }
            })?;
            results.push((path, manifest));
        }
    }
    Ok(())
}
