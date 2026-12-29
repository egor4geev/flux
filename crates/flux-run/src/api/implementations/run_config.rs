use super::super::enums::config_source::ConfigSource;
use super::super::enums::run_kind::RunKind;
use super::super::enums::run_language::RunLanguage;
use super::super::structs::run_config::RunConfig;

impl RunConfig {
    /// Creates a new project configuration skeleton for the UI editor modal.
    pub fn new_project(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind: RunKind::App,
            language: RunLanguage::Generic,
            source: ConfigSource::Project,
            source_label: ".flux/run.toml".into(),
            command: String::new(),
            args: Vec::new(),
            cwd: Some("${projectRoot}".into()),
            pre_launch: None,
            env: Vec::new(),
        }
    }

    /// Formats the full display command string (`command` plus `args` when split).
    pub fn display_command(&self) -> String {
        if self.args.is_empty() {
            self.command.clone()
        } else {
            let mut parts = vec![self.command.clone()];
            parts.extend(self.args.iter().cloned());
            parts.join(" ")
        }
    }
}
