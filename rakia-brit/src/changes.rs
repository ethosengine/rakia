//! Change detection — which files changed between two commits.
//!
//! Uses gix's object-store tree diff — no `git` CLI shell-out.
//! The comparison walks the trees of two commits and reports every path
//! that was added, modified, or removed.
//!
//! Rename tracking is explicitly enabled so that a rename `foo.rs → bar.rs`
//! emits **both** paths.  Without it, gix only reports the destination path.

use std::collections::BTreeSet;
use std::ops::ControlFlow;
use std::path::Path;

/// Errors from change detection.
#[derive(Debug, thiserror::Error)]
pub enum ChangeError {
    /// Failed to open the repository.
    #[error("failed to open repository: {0}")]
    OpenRepo(String),
    /// Failed to parse a revision.
    #[error("failed to parse revision '{rev}': {msg}")]
    ParseRev {
        /// The revision string that failed to parse.
        rev: String,
        /// The underlying parse error message.
        msg: String,
    },
    /// Failed to diff trees.
    #[error("diff error: {0}")]
    Diff(String),
    /// Generic gix error.
    #[error("gix error: {0}")]
    Gix(String),
    /// Repository discovery failed.
    #[error("repo discovery failed: {0}")]
    Repo(String),
    /// Ref resolution failed.
    #[error("ref resolution failed: {0}")]
    Resolve(String),
}

/// Compute the list of changed file paths between two revisions.
///
/// Returns workspace-relative paths sorted alphabetically (BTreeSet order).
/// Includes additions, modifications, deletions, and renames — any path touched
/// between `baseline_rev` and `head_rev`.
///
/// For renames, **both** the source (old) path and the destination (new) path are
/// included so that downstream gates on either side get a true positive.
///
/// Uses gix's tree diff with explicit rewrite tracking — no `git` binary shell-out.
pub fn changed_paths_since(repo_path: &Path, baseline_rev: &str, head_rev: &str) -> Result<Vec<String>, ChangeError> {
    let repo = gix::open(repo_path).map_err(|e| ChangeError::OpenRepo(e.to_string()))?;

    let baseline_id = repo
        .rev_parse_single(baseline_rev)
        .map_err(|e| ChangeError::ParseRev {
            rev: baseline_rev.to_string(),
            msg: e.to_string(),
        })?
        .detach();

    let head_id = repo
        .rev_parse_single(head_rev)
        .map_err(|e| ChangeError::ParseRev {
            rev: head_rev.to_string(),
            msg: e.to_string(),
        })?
        .detach();

    let baseline_commit = repo
        .find_object(baseline_id)
        .map_err(|e| ChangeError::Gix(e.to_string()))?
        .try_into_commit()
        .map_err(|e| ChangeError::Gix(e.to_string()))?;

    let head_commit = repo
        .find_object(head_id)
        .map_err(|e| ChangeError::Gix(e.to_string()))?
        .try_into_commit()
        .map_err(|e| ChangeError::Gix(e.to_string()))?;

    let baseline_tree = baseline_commit.tree().map_err(|e| ChangeError::Gix(e.to_string()))?;
    let head_tree = head_commit.tree().map_err(|e| ChangeError::Gix(e.to_string()))?;

    let mut changed: BTreeSet<String> = BTreeSet::new();

    // `for_each_to_obtain_tree` diffs baseline_tree -> head_tree.
    //
    // Rewrite tracking is explicitly enabled (gix_diff::Rewrites::default()) so that
    // renames surface as `Change::Rewrite { source_location, location, .. }` rather
    // than being silently collapsed into only the destination path.
    //
    // For non-rename changes, `change.location()` is the only relevant path.
    // For renames/copies (`Rewrite` variant), we emit BOTH source_location (old) and
    // location (new) so that callers gating on either path get a true positive.
    baseline_tree
        .changes()
        .map_err(|e| ChangeError::Diff(e.to_string()))?
        .options(|opts| {
            opts.track_rewrites(Some(gix::diff::Rewrites::default()));
        })
        .for_each_to_obtain_tree(&head_tree, |change| {
            use gix::object::tree::diff::Change;
            match change {
                Change::Rewrite {
                    source_location,
                    location,
                    ..
                } => {
                    changed.insert(source_location.to_string());
                    changed.insert(location.to_string());
                }
                other => {
                    changed.insert(other.location().to_string());
                }
            }
            Ok::<_, std::convert::Infallible>(ControlFlow::Continue(()))
        })
        .map_err(|e| ChangeError::Diff(e.to_string()))?;

    Ok(changed.into_iter().collect())
}

/// Resolve a ref or rev-spec (e.g. "HEAD", "main", "abc1234", "refs/notes/...")
/// to a 40-char hex commit SHA.
pub fn resolve_ref(repo_path: &Path, refspec: &str) -> Result<String, ChangeError> {
    let repo = gix::open(repo_path).map_err(|e| ChangeError::Repo(e.to_string()))?;
    let commit = repo
        .rev_parse_single(refspec)
        .map_err(|e| ChangeError::Resolve(format!("{e}")))?;
    Ok(commit.to_hex().to_string())
}

/// Return the commit SHA that HEAD currently points to.
pub fn head_commit(repo_path: &Path) -> Result<String, ChangeError> {
    resolve_ref(repo_path, "HEAD")
}

#[cfg(test)]
mod resolve_tests {
    use super::*;
    use std::process::Command;
    use tempfile::TempDir;

    fn init_repo() -> (TempDir, std::path::PathBuf) {
        let dir = TempDir::new().expect("temp");
        let path = dir.path().to_path_buf();
        Command::new("git")
            .args(["init", "-q"])
            .current_dir(&path)
            .status()
            .expect("init");
        Command::new("git")
            .args(["config", "user.email", "t@t.t"])
            .current_dir(&path)
            .status()
            .expect("");
        Command::new("git")
            .args(["config", "user.name", "t"])
            .current_dir(&path)
            .status()
            .expect("");
        Command::new("git")
            .args(["commit", "--allow-empty", "-q", "-m", "init"])
            .current_dir(&path)
            .status()
            .expect("commit");
        (dir, path)
    }

    #[test]
    fn resolve_head_returns_40_hex() {
        let (_keep, path) = init_repo();
        let sha = head_commit(&path).expect("head");
        assert_eq!(sha.len(), 40);
        assert!(sha.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn resolve_ref_matches_head_for_head() {
        let (_keep, path) = init_repo();
        let from_head = head_commit(&path).expect("head");
        let from_resolve = resolve_ref(&path, "HEAD").expect("resolve");
        assert_eq!(from_head, from_resolve);
    }
}
