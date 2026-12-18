use std::collections::BTreeMap;

use crate::base::model::settings::AgentsSettings;

impl Default for AgentsSettings {
    fn default() -> Self {
        Self {
            default: None,
            diff_tabs: true,
            flux_tools: true,
            share_selection: true,
            restore_sessions: true,
            shell_commands: true,
            system_notifications: true,
            overrides: BTreeMap::new(),
        }
    }
}
