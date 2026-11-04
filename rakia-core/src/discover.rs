//! Manifest discovery — find the manifests this checkout tracks, including initialized submodules;
//! never a sibling worktree's.

use std::path::{Path, PathBuf};
use std::process::Command;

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

/// Discover and parse the manifests this checkout tracks, including initialized submodules;
/// never a sibling worktree's.
///
/// "Tracked" means in the index (`git ls-files`), so a new manifest is discovered once it is
/// staged. git cannot list untracked files across submodules, so an unstaged one is not seen.
/// Outside a git work tree the filesystem walk is used, skipping nested clones and linked
/// worktrees but walking submodules.
pub fn discover_manifests(root: &Path) -> Result<Vec<(PathBuf, BuildManifest)>, DiscoverError> {
    let mut results = Vec::new();
    if let Some(paths) = tracked_manifest_paths(root) {
        for path in paths {
            match std::fs::metadata(&path) {
                Ok(metadata) if metadata.is_file() => read_manifest(&path, &mut results)?,
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }
    } else {
        walk_dir(root, &mut results)?;
    }
    results.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(results)
}

fn tracked_manifest_paths(root: &Path) -> Option<Vec<PathBuf>> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .arg("ls-files")
        .arg("-z")
        .arg("--recurse-submodules")
        .arg("--")
        .arg("build-manifest.json")
        .arg(":(glob)**/build-manifest.json")
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    Some(
        output
            .stdout
            .split(|byte| *byte == 0)
            .filter(|path| !path.is_empty())
            .map(|path| root.join(String::from_utf8_lossy(path).into_owned()))
            .collect(),
    )
}

fn walk_dir(dir: &Path, results: &mut Vec<(PathBuf, BuildManifest)>) -> Result<(), DiscoverError> {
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
            if is_separate_git_work_tree(&path)? {
                continue;
            }
            walk_dir(&path, results)?;
        } else if entry.file_name() == "build-manifest.json" {
            read_manifest(&path, results)?;
        }
    }
    Ok(())
}

fn is_separate_git_work_tree(dir: &Path) -> Result<bool, DiscoverError> {
    let git_marker = dir.join(".git");
    if git_marker.is_dir() {
        return Ok(true);
    }
    if !git_marker.is_file() {
        return Ok(false);
    }

    let content = std::fs::read_to_string(git_marker)?;
    let Some(gitdir) = content
        .lines()
        .next()
        .and_then(|line| line.trim().strip_prefix("gitdir:"))
    else {
        return Ok(false);
    };

    let gitdir = Path::new(gitdir.trim());
    if gitdir.components().any(|component| component.as_os_str() == "modules") {
        return Ok(false);
    }

    Ok(gitdir
        .components()
        .any(|component| component.as_os_str() == "worktrees"))
}

fn read_manifest(path: &Path, results: &mut Vec<(PathBuf, BuildManifest)>) -> Result<(), DiscoverError> {
    let content = std::fs::read_to_string(path)?;
    let manifest: BuildManifest = serde_json::from_str(&content).map_err(|e| DiscoverError::Parse {
        path: path.to_path_buf(),
        source: e,
    })?;
    results.push((path.to_path_buf(), manifest));
    Ok(())
}
