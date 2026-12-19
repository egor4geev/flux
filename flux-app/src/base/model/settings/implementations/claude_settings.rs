use crate::base::model::settings::ClaudeSettings;

impl Default for ClaudeSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            path: None,
            model: None,
            effort: None,
            permission_mode: None,
            diff_tabs: true,
            share_selection: true,
            show_limits: true,
            extra_args: Vec::new(),
            restore_sessions: true,
            flux_tools: true,
            report_problems: true,
            answer_commands: true,
            system_notifications: true,
            country_check: true,
            blocked_countries: vec!["RU".to_string()],
            proxy: flux_agent::ProxyConfig::System,
        }
    }
}
