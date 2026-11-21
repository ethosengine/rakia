//! Input pattern selection shared by planners and fingerprinting callers.

/// Which classes of a step's inputs to select.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputSelection {
    /// Select source inputs while excluding the step's own build process.
    Sources,
    /// Select source and build-process inputs together.
    All,
}

/// Include and exclude patterns for a selected input class.
pub struct InputPatterns {
    /// Patterns included in the selection.
    pub include: Vec<String>,
    /// Patterns subtracted from the included paths.
    pub exclude: Vec<String>,
}

/// Return input patterns for the requested selection.
///
/// `All` is sources then build-process entries, each build-process entry with its
/// `@functionName` suffix stripped, so it names the file the classified planner matches.
/// `Sources` excludes the step's own build-process paths, stripped the same way.
/// Neither is the legacy union, which passes the suffix to the glob unchanged; callers
/// that must keep legacy bytes build that union themselves.
#[must_use]
pub fn step_input_patterns(sources: &[String], build_process: &[String], selection: InputSelection) -> InputPatterns {
    match selection {
        InputSelection::Sources => InputPatterns {
            include: sources.to_vec(),
            exclude: build_process
                .iter()
                .map(|entry| strip_function_suffix(entry).to_string())
                .collect(),
        },
        InputSelection::All => {
            let mut include = sources.to_vec();
            include.extend(
                build_process
                    .iter()
                    .map(|entry| strip_function_suffix(entry).to_string()),
            );
            InputPatterns {
                include,
                exclude: Vec::new(),
            }
        }
    }
}

/// Strip an optional trailing `@functionName` suffix from a build-process entry.
///
/// Only a final `@` followed by an identifier (`[A-Za-z][A-Za-z0-9_]*`, the manifest
/// schema's suffix) is a suffix, so a path that contains `@` elsewhere (`@scope/pkg`) is
/// returned whole.
#[must_use]
pub fn strip_function_suffix(entry: &str) -> &str {
    match entry.rsplit_once('@') {
        Some((path, name)) if !path.is_empty() && is_function_name(name) => path,
        _ => entry,
    }
}

fn is_function_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|first| first.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_function_suffix_when_present() {
        assert_eq!(strip_function_suffix("Jenkinsfile@buildApp"), "Jenkinsfile");
        assert_eq!(strip_function_suffix("Jenkinsfile"), "Jenkinsfile");
        assert_eq!(strip_function_suffix("ci/Jenkinsfile@build_app2"), "ci/Jenkinsfile");
    }

    #[test]
    fn keeps_paths_that_contain_at_outside_a_suffix() {
        assert_eq!(
            strip_function_suffix("node_modules/@scope/pkg"),
            "node_modules/@scope/pkg"
        );
        assert_eq!(
            strip_function_suffix("node_modules/@scope/pkg/**"),
            "node_modules/@scope/pkg/**"
        );
        assert_eq!(
            strip_function_suffix("@scope/pkg/Jenkinsfile@build"),
            "@scope/pkg/Jenkinsfile"
        );
        assert_eq!(strip_function_suffix("ci/file@1x"), "ci/file@1x");
        assert_eq!(strip_function_suffix("@build"), "@build");
    }

    #[test]
    fn all_is_sources_then_stripped_build_process() {
        let sources = vec!["src/**".to_string(), "shared/**".to_string()];
        let build_process = vec!["Jenkinsfile@buildApp".to_string(), "Cargo.toml".to_string()];

        let patterns = step_input_patterns(&sources, &build_process, InputSelection::All);

        assert_eq!(
            patterns.include,
            vec!["src/**", "shared/**", "Jenkinsfile", "Cargo.toml"]
        );
        assert!(patterns.exclude.is_empty());
    }

    #[test]
    fn sources_excludes_stripped_build_process_entries() {
        let sources = vec!["project/**".to_string()];
        let build_process = vec!["project/Jenkinsfile@buildApp".to_string()];

        let patterns = step_input_patterns(&sources, &build_process, InputSelection::Sources);

        assert_eq!(patterns.include, sources);
        assert_eq!(patterns.exclude, vec!["project/Jenkinsfile"]);
    }
}
