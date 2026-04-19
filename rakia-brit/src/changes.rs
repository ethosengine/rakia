//! Change detection — which files changed between two commits.
//!
//! Uses gix's object-store tree diff — no `git` CLI shell-out.
//! The comparison walks the trees of two commits and reports every path
//! that was added, modified, or removed.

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
}

/// Compute the list of changed file paths between two revisions.
///
/// Returns workspace-relative paths sorted alphabetically (BTreeSet order).
/// Includes additions, modifications, and deletions — any path touched
/// between `baseline_rev` and `head_rev`.
///
/// Uses gix's tree diff — no `git` binary shell-out.
pub fn changed_paths_since(
    repo_path: &Path,
    baseline_rev: &str,
    head_rev: &str,
) -> Result<Vec<String>, ChangeError> {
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

    let baseline_tree = baseline_commit
        .tree()
        .map_err(|e| ChangeError::Gix(e.to_string()))?;
    let head_tree = head_commit
        .tree()
        .map_err(|e| ChangeError::Gix(e.to_string()))?;

    let mut changed: BTreeSet<String> = BTreeSet::new();

    // `for_each_to_obtain_tree` diffs baseline_tree -> head_tree.
    // Each `Change` carries a `location()` method returning a BStr path.
    // The callback returns `Ok(ControlFlow::Continue(()))` to keep iterating.
    baseline_tree
        .changes()
        .map_err(|e| ChangeError::Diff(e.to_string()))?
        .for_each_to_obtain_tree(&head_tree, |change| {
            let path = change.location().to_string();
            changed.insert(path);
            Ok::<_, std::convert::Infallible>(ControlFlow::Continue(()))
        })
        .map_err(|e| ChangeError::Diff(e.to_string()))?;

    Ok(changed.into_iter().collect())
}
