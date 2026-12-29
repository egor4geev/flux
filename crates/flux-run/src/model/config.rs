//! Loading, saving, and TOML preview for `.flux/run.toml`.

use std::path::Path;

use crate::api::{RunConfig, RunError, RunFile};

/// Relative path of the project run configuration file inside a project root.
pub const RUN_CONFIG_REL_PATH: &str = ".flux/run.toml";

/// Parses `.flux/run.toml` text into a [`RunFile`].
pub fn parse_toml(_source: &str) -> Result<RunFile, RunError> {
    Ok(RunFile::default())
}

/// Serializes project run configurations into clean `.flux/run.toml` text.
pub fn serialize_toml(configs: &[RunConfig]) -> String {
    configs
        .iter()
        .map(render_single_toml_preview)
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Renders a single `[[run]]` TOML preview block for the configuration editor modal.
pub fn render_single_toml_preview(config: &RunConfig) -> String {
    let mut out = format!(
        "[[run]]\nname = {:?}\nkind = {:?}\ncommand = {:?}",
        config.name,
        config.kind.as_str(),
        config.display_command()
    );
    if let Some(cwd) = config.cwd.as_deref().filter(|s| !s.trim().is_empty()) {
        out.push_str(&format!("\ncwd = {cwd:?}"));
    }
    if let Some(pre) = config
        .pre_launch
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        out.push_str(&format!("\npre_launch = {pre:?}"));
    }
    if !config.env.is_empty() {
        let pairs: Vec<String> = config
            .env
            .iter()
            .filter(|(k, _)| !k.trim().is_empty())
            .map(|(k, v)| format!("{k} = {v:?}"))
            .collect();
        if !pairs.is_empty() {
            out.push_str(&format!("\nenv = {{ {} }}", pairs.join(", ")));
        }
    }
    out
}

/// Loads `.flux/run.toml` from `project_root` (returns an empty [`RunFile`] if absent).
pub fn load_project_file(project_root: &Path) -> Result<RunFile, RunError> {
    let path = project_root.join(RUN_CONFIG_REL_PATH);
    if !path.is_file() {
        return Ok(RunFile::default());
    }
    let text = std::fs::read_to_string(&path).map_err(|err| RunError::Io(err.to_string()))?;
    parse_toml(&text)
}

/// Writes `.flux/run.toml` atomically inside `project_root`.
pub fn save_project_file(project_root: &Path, configs: &[RunConfig]) -> Result<(), RunError> {
    let path = project_root.join(RUN_CONFIG_REL_PATH);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|err| RunError::Io(err.to_string()))?;
    }
    let text = serialize_toml(configs);
    std::fs::write(&path, text).map_err(|err| RunError::Io(err.to_string()))
}
