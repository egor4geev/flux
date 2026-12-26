use std::collections::BTreeMap;

use crate::model::settings::{AgentsSettings, SubagentWorktree, TypingSpeed};

impl Default for AgentsSettings {
    fn default() -> Self {
        Self {
            default: None,
            diff_tabs: true,
            flux_tools: true,
            flux_instructions: true,
            subagent_worktree: SubagentWorktree::default(),
            share_selection: true,
            restore_sessions: true,
            shell_commands: true,
            system_notifications: true,
            typing: true,
            typing_speed: TypingSpeed::default(),
            overrides: BTreeMap::new(),
        }
    }
}
