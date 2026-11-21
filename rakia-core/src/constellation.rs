//! Constellation builder — constructs the build DAG from manifests.
//!
//! A constellation is the complete dependency graph of all build steps
//! across all manifests in the repository. Steps are qualified by pipeline
//! name (e.g., `elohim:build-angular`). Cross-manifest dependencies are
//! resolved by qualified name lookup.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::path::PathBuf;

use globset::{Glob, GlobSet, GlobSetBuilder};

use crate::generated_types::{AffectedReason, InputClass, Kind};
use crate::inputs::{step_input_patterns, InputSelection};
use crate::manifest::BuildManifest;

/// Errors from constellation building.
#[derive(Debug, thiserror::Error)]
pub enum ConstellationError {
    /// A dependency target was not found in any manifest.
    #[error("unresolved dependency: step '{from}' depends on '{target}' which does not exist")]
    UnresolvedDependency {
        /// The step that declares the dependency.
        from: String,
        /// The target that could not be found.
        target: String,
    },
    /// The dependency graph contains a cycle.
    #[error("dependency cycle detected in the constellation")]
    CycleDetected,
    /// Glob pattern error.
    #[error("invalid glob pattern '{pattern}': {source}")]
    GlobError {
        /// The problematic pattern.
        pattern: String,
        /// The glob parse error.
        source: globset::Error,
    },
}

/// A build step qualified by its pipeline name.
#[derive(Debug, Clone)]
pub struct QualifiedStep {
    /// Fully qualified name: `pipeline:step`.
    pub qualified_name: String,
    /// The pipeline this step belongs to.
    pub pipeline: String,
    /// The step name within the pipeline.
    pub step_name: String,
    /// Step description.
    pub description: String,
    /// Source glob patterns for change detection.
    pub source_patterns: Vec<String>,
    /// Build process files (for fingerprinting).
    pub build_process: Vec<String>,
    /// Output artifact names.
    pub artifacts: Vec<String>,
    /// Resolved dependency names (fully qualified).
    pub resolved_depends: Vec<String>,
    /// Path to the manifest file this step came from.
    pub manifest_path: PathBuf,
}

/// The complete build constellation — all steps and their dependencies.
pub struct Constellation {
    /// All steps, keyed by qualified name.
    pub steps: BTreeMap<String, QualifiedStep>,
}

impl Constellation {
    /// Get a step by qualified name.
    #[must_use]
    pub fn get_step(&self, name: &str) -> Option<&QualifiedStep> {
        self.steps.get(name)
    }
}

/// Build a constellation from discovered manifests.
///
/// Resolves cross-manifest dependencies, validates that all targets exist,
/// and checks for cycles.
pub fn build_constellation(manifests: &[(PathBuf, BuildManifest)]) -> Result<Constellation, ConstellationError> {
    let mut steps = BTreeMap::new();

    // Phase 1: collect all steps with qualified names
    for (path, manifest) in manifests {
        for (step_name, step) in &manifest.steps {
            let qualified = format!("{}:{}", manifest.pipeline, step_name);
            let q_step = QualifiedStep {
                qualified_name: qualified.clone(),
                pipeline: manifest.pipeline.clone(),
                step_name: step_name.clone(),
                description: step.description.clone(),
                source_patterns: step.inputs.sources.clone(),
                build_process: step.inputs.build_process.clone(),
                artifacts: step.outputs.artifacts.clone(),
                resolved_depends: Vec::new(),
                manifest_path: path.clone(),
            };
            // Discovery prevents sibling-worktree copies; other duplicate names retain last-write-wins behavior.
            steps.insert(qualified, q_step);
        }
    }

    // Phase 2: resolve dependencies
    let step_names: HashSet<String> = steps.keys().cloned().collect();
    for (_path, manifest) in manifests {
        for (step_name, step) in &manifest.steps {
            let from = format!("{}:{}", manifest.pipeline, step_name);
            for dep in &step.depends {
                // Qualify intra-pipeline refs: "build-angular" -> "elohim:build-angular"
                let target = if dep.contains(':') {
                    dep.clone()
                } else {
                    format!("{}:{}", manifest.pipeline, dep)
                };

                if !step_names.contains(&target) {
                    return Err(ConstellationError::UnresolvedDependency {
                        from: from.clone(),
                        target,
                    });
                }

                let resolved_depends = &mut steps
                    .get_mut(&from)
                    .expect("step was inserted in Phase 1 before dependency resolution")
                    .resolved_depends;
                if !resolved_depends.contains(&target) {
                    resolved_depends.push(target);
                }
            }
        }
    }

    let constellation = Constellation { steps };

    // Phase 3: cycle detection via DFS
    if has_cycle(&constellation) {
        return Err(ConstellationError::CycleDetected);
    }

    Ok(constellation)
}

/// Check for cycles using DFS with three-color marking.
fn has_cycle(constellation: &Constellation) -> bool {
    #[derive(Clone, Copy, PartialEq)]
    enum Color {
        White,
        Gray,
        Black,
    }

    let mut colors: BTreeMap<&str, Color> = constellation.steps.keys().map(|k| (k.as_str(), Color::White)).collect();

    fn dfs<'a>(node: &'a str, constellation: &'a Constellation, colors: &mut BTreeMap<&'a str, Color>) -> bool {
        colors.insert(node, Color::Gray);
        if let Some(step) = constellation.steps.get(node) {
            for dep in &step.resolved_depends {
                // `.copied()` releases the immutable borrow of `colors` before the
                // guard, so the recursive `dfs` can take `colors` mutably (Color: Copy).
                match colors.get(dep.as_str()).copied() {
                    Some(Color::Gray) => return true, // back edge = cycle
                    Some(Color::White) if dfs(dep, constellation, colors) => {
                        return true;
                    }
                    _ => {}
                }
            }
        }
        colors.insert(node, Color::Black);
        false
    }

    let keys: Vec<String> = constellation.steps.keys().cloned().collect();
    for key in &keys {
        if colors[key.as_str()] == Color::White && dfs(key, constellation, &mut colors) {
            return true;
        }
    }

    false
}

/// Given a constellation and a list of changed file paths, determine which
/// steps are affected and return a topological execution plan.
pub fn plan_from_changes(
    constellation: &Constellation,
    changed_paths: &[String],
) -> Result<TopoPlan, ConstellationError> {
    // Phase 1: find directly affected steps by matching changed paths against source globs
    let mut affected: BTreeMap<String, Vec<AffectedReason>> = BTreeMap::new();

    for (name, step) in &constellation.steps {
        // Combine source patterns and build_process patterns for matching
        let mut all_patterns: Vec<String> = step.source_patterns.clone();
        all_patterns.extend(step.build_process.iter().cloned());
        let glob_set = build_glob_set(&all_patterns)?;
        for path in changed_paths {
            if glob_set.is_match(path) {
                affected.entry(name.clone()).or_default().push(AffectedReason {
                    kind: Kind::ChangedFile,
                    input_class: None,
                    path: Some(path.clone()),
                    upstream: None,
                });
                break; // one match is enough
            }
        }
    }

    if affected.is_empty() {
        return Ok(TopoPlan { levels: vec![] });
    }

    // Phase 2: propagate to dependents (deep)
    let mut queue: VecDeque<String> = affected.keys().cloned().collect();
    let mut visited: HashSet<String> = affected.keys().cloned().collect();

    while let Some(step_name) = queue.pop_front() {
        for (name, step) in &constellation.steps {
            if step.resolved_depends.contains(&step_name) && !visited.contains(name) {
                affected.entry(name.clone()).or_default().push(AffectedReason {
                    kind: Kind::UpstreamNode,
                    input_class: None,
                    path: None,
                    upstream: Some(step_name.clone()),
                });
                visited.insert(name.clone());
                queue.push_back(name.clone());
            }
        }
    }

    // Phase 3: topological sort of affected steps into parallelizable levels
    topo_sort_affected(constellation, &affected)
}

/// Determine affected steps with source, build-process, and upstream provenance.
pub fn plan_from_changes_classified(
    constellation: &Constellation,
    changed_paths: &[String],
    selection: InputSelection,
) -> Result<TopoPlan, ConstellationError> {
    let mut affected: BTreeMap<String, Vec<AffectedReason>> = BTreeMap::new();

    for (name, step) in &constellation.steps {
        let source_patterns = step_input_patterns(&step.source_patterns, &step.build_process, InputSelection::Sources);
        let source_globs = build_glob_set(&source_patterns.include)?;
        let build_process_globs = build_glob_set(&source_patterns.exclude)?;

        if let Some(path) = changed_paths
            .iter()
            .find(|path| source_globs.is_match(path.as_str()) && !build_process_globs.is_match(path.as_str()))
        {
            affected.entry(name.clone()).or_default().push(AffectedReason {
                kind: Kind::ChangedFile,
                input_class: Some(InputClass::Sources),
                path: Some(path.clone()),
                upstream: None,
            });
        }

        let build_process_path = match selection {
            InputSelection::All => changed_paths
                .iter()
                .find(|path| build_process_globs.is_match(path.as_str())),
            InputSelection::Sources => None,
        };
        if let Some(path) = build_process_path {
            affected.entry(name.clone()).or_default().push(AffectedReason {
                kind: Kind::ChangedFile,
                input_class: Some(InputClass::BuildProcess),
                path: Some(path.clone()),
                upstream: None,
            });
        }
    }

    if affected.is_empty() {
        return Ok(TopoPlan { levels: vec![] });
    }

    let mut queue: VecDeque<String> = affected.keys().cloned().collect();
    let mut selected: HashSet<String> = affected.keys().cloned().collect();

    while let Some(step_name) = queue.pop_front() {
        for (name, step) in &constellation.steps {
            if step.resolved_depends.contains(&step_name) && selected.insert(name.clone()) {
                affected.entry(name.clone()).or_default();
                queue.push_back(name.clone());
            }
        }
    }

    for (name, reasons) in &mut affected {
        let mut selected_dependencies: Vec<&str> = constellation.steps[name]
            .resolved_depends
            .iter()
            .filter(|dependency| selected.contains(dependency.as_str()))
            .map(String::as_str)
            .collect();
        selected_dependencies.sort();
        selected_dependencies.dedup();

        for dependency in selected_dependencies {
            reasons.push(AffectedReason {
                kind: Kind::UpstreamNode,
                input_class: Some(InputClass::Upstream),
                path: None,
                upstream: Some(dependency.to_string()),
            });
        }
    }

    topo_sort_affected(constellation, &affected)
}

/// A topological execution plan grouped by dependency level.
///
/// Each inner vec is a set of steps that can execute in parallel,
/// each paired with the reasons it was marked affected.
#[derive(Debug, Clone)]
pub struct TopoPlan {
    pub levels: Vec<Vec<(QualifiedStep, Vec<AffectedReason>)>>,
}

impl TopoPlan {
    /// Check if the plan is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.levels.is_empty()
    }

    /// Total number of steps across all levels.
    #[must_use]
    pub fn total_steps(&self) -> usize {
        self.levels.iter().map(Vec::len).sum()
    }
}

fn topo_sort_affected(
    constellation: &Constellation,
    affected: &BTreeMap<String, Vec<AffectedReason>>,
) -> Result<TopoPlan, ConstellationError> {
    let affected_set: HashSet<&str> = affected.keys().map(String::as_str).collect();

    // Compute in-degree (only counting deps within the affected set)
    let mut in_degree: BTreeMap<&str, usize> = BTreeMap::new();
    for name in affected.keys() {
        let step = &constellation.steps[name];
        let count = step
            .resolved_depends
            .iter()
            .filter(|d| affected_set.contains(d.as_str()))
            .collect::<HashSet<_>>()
            .len();
        in_degree.insert(name.as_str(), count);
    }

    let mut levels = Vec::new();
    let mut current_level: Vec<&str> = in_degree
        .iter()
        .filter(|(_, &deg)| deg == 0)
        .map(|(&name, _)| name)
        .collect();
    current_level.sort();

    while !current_level.is_empty() {
        let level_steps: Vec<(QualifiedStep, Vec<AffectedReason>)> = current_level
            .iter()
            .map(|&name| {
                let step = constellation.steps[name].clone();
                let reasons = affected[name].clone();
                (step, reasons)
            })
            .collect();

        let mut next_level: Vec<&str> = Vec::new();
        for &completed in &current_level {
            for (name, step) in &constellation.steps {
                if affected_set.contains(name.as_str()) && step.resolved_depends.iter().any(|d| d == completed) {
                    if let Some(deg) = in_degree.get_mut(name.as_str()) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            next_level.push(name.as_str());
                        }
                    }
                }
            }
        }

        levels.push(level_steps);
        next_level.sort();
        current_level = next_level;
    }

    Ok(TopoPlan { levels })
}

fn build_glob_set(patterns: &[String]) -> Result<GlobSet, ConstellationError> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        let glob = Glob::new(pattern).map_err(|e| ConstellationError::GlobError {
            pattern: pattern.clone(),
            source: e,
        })?;
        builder.add(glob);
    }
    builder.build().map_err(|e| ConstellationError::GlobError {
        pattern: "<combined>".to_string(),
        source: e,
    })
}
