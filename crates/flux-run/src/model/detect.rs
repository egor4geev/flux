//! Auto-detection of run targets from project manifests.

use std::path::Path;

use crate::api::RunConfig;
use crate::model::config::load_project_file;

/// Auto-detects launchable targets in `project_root` (Cargo, Node, Python, Go, CMake, Make).
pub fn detect_project(_project_root: &Path) -> Vec<RunConfig> {
    Vec::new()
}

/// Returns project-defined configs from `.flux/run.toml` followed by auto-detected targets.
pub fn load_all(project_root: &Path) -> Vec<RunConfig> {
    let mut configs = load_project_file(project_root)
        .map(|file| file.configs)
        .unwrap_or_default();
    configs.extend(detect_project(project_root));
    configs
}
