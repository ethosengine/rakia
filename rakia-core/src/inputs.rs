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
/// `All` preserves the current source-then-build-process union verbatim.
/// `Sources` excludes the step's own build-process paths after stripping
/// optional function-name suffixes.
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
            include.extend(build_process.iter().cloned());
            InputPatterns {
                include,
                exclude: Vec::new(),
            }
        }
    }
}

/// Strip an optional `@functionName` suffix from a build-process entry.
#[must_use]
pub fn strip_function_suffix(entry: &str) -> &str {
    entry.split_once('@').map_or(entry, |(path, _)| path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_function_suffix_when_present() {
        assert_eq!(strip_function_suffix("Jenkinsfile@buildApp"), "Jenkinsfile");
        assert_eq!(strip_function_suffix("Jenkinsfile"), "Jenkinsfile");
    }

    #[test]
    fn all_preserves_source_then_build_process_union() {
        let sources = vec!["src/**".to_string(), "shared/**".to_string()];
        let build_process = vec!["Jenkinsfile@buildApp".to_string(), "Cargo.toml".to_string()];

        let patterns = step_input_patterns(&sources, &build_process, InputSelection::All);

        assert_eq!(
            patterns.include,
            vec!["src/**", "shared/**", "Jenkinsfile@buildApp", "Cargo.toml"]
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
