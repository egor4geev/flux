use std::collections::{BTreeMap, BTreeSet};

use gpui::Global;

#[cfg(test)]
use crate::model::settings::parse;
use crate::model::settings::{
    AgentsSettings, AppearanceSettings, ClaudeSettings, EditorSettings, LandscapeSettings,
    MarkdownLayout, PROFILE, PanelsSettings, ProjectSettings, Settings, ToolLayout,
    UpdatePreference, UpdateSettings, WelcomeSettings,
};

impl Default for Settings {
    fn default() -> Self {
        Self {
            profile: PROFILE,
            auto_install_servers: true,
            update_method: UpdatePreference::default(),
            log_branches: true,
            group_changed_files: false,
            do_not_disturb: false,
            notification_displays: BTreeMap::new(),
            share_usage: crate::telemetry::default_share_usage(),
            share_usage_explicit: false,
            confirm_terminate: true,
            disabled_plugins: BTreeSet::new(),
            dev_plugins: Vec::new(),
            plugin_values: BTreeMap::new(),
            confirm_plugin_tools: BTreeMap::new(),
            claude: ClaudeSettings::default(),
            appearance: AppearanceSettings::default(),
            landscape: LandscapeSettings::default(),
            panels: PanelsSettings::default(),
            check_plugin_updates: true,
            ignored_suggestions: BTreeSet::new(),
            projects: ProjectSettings::default(),
            markdown_layout: MarkdownLayout::default(),
            editor: EditorSettings::default(),
            welcome: WelcomeSettings::default(),
            updates: UpdateSettings::default(),
            memory_in_status_bar: true,
            shared_board_sites: false,
            lsp: serde_json::Map::new(),
            agents: AgentsSettings::default(),
            unknown: serde_json::Map::new(),
            error: None,
            path: None,
        }
    }
}

impl Global for Settings {}

impl Settings {
    /// The appearance (but the language), the landscapes and the places of the tools as a new
    /// profile has them. The rest stays: what a project starts with, the status bar's items, the
    /// keys Flux doesn't know.
    pub fn reset_look(&mut self) {
        self.appearance = AppearanceSettings {
            language: self.appearance.language,
            ..AppearanceSettings::default()
        };
        self.landscape = LandscapeSettings::default();
        self.panels.tools = ToolLayout::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notification_center::Display;

    #[test]
    fn broken_or_partial_files_give_defaults() {
        assert_eq!(parse("not json"), Settings::default());
        assert_eq!(parse("{}"), Settings::default());
        assert_eq!(
            parse(r#"{"profile": 10, "language_servers": {"auto_install": "no"}}"#),
            Settings::default()
        );
        // An unknown display or a wrong type drops only that entry.
        let parsed = parse(
            r#"{"notifications": {"do_not_disturb": 1, "groups": {"git": "log", "files": "loud", "terminal": 3}}}"#,
        );
        assert!(!parsed.do_not_disturb);
        assert_eq!(
            parsed.notification_displays,
            BTreeMap::from([("git".to_string(), Display::LogOnly)])
        );
    }
}
