use serde::Deserialize;

use crate::model::manifest::{
    ClaudeActionSpec, ClaudeToolSpec, CommandSpec, HelperSpec, IconThemeSpec, MenuSpec,
    RawDebugAdapter, RawGrammar, RawLanguage, RawLanguageServer, RawNotifications, RawPermissions,
    RawSetting, StatusItemSpec, ThemeSpec, ToolWindowSpec, TriggerSpec,
};

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub(in crate::model::manifest) struct RawManifest {
    pub(in crate::model::manifest) id: String,
    pub(in crate::model::manifest) name: String,
    pub(in crate::model::manifest) version: String,
    pub(in crate::model::manifest) api: String,
    #[serde(default)]
    pub(in crate::model::manifest) authors: Vec<String>,
    #[serde(default)]
    pub(in crate::model::manifest) description: String,
    pub(in crate::model::manifest) repository: Option<String>,
    pub(in crate::model::manifest) icon: Option<String>,
    pub(in crate::model::manifest) wasm: Option<String>,
    #[serde(default)]
    pub(in crate::model::manifest) permissions: RawPermissions,
    #[serde(default)]
    pub(in crate::model::manifest) notifications: RawNotifications,
    #[serde(default)]
    pub(in crate::model::manifest) commands: Vec<CommandSpec>,
    #[serde(default)]
    pub(in crate::model::manifest) tool_windows: Vec<ToolWindowSpec>,
    #[serde(default)]
    pub(in crate::model::manifest) status_items: Vec<StatusItemSpec>,
    #[serde(default)]
    pub(in crate::model::manifest) settings: Vec<RawSetting>,
    #[serde(default)]
    pub(in crate::model::manifest) menus: Vec<MenuSpec>,
    #[serde(default)]
    pub(in crate::model::manifest) languages: Vec<RawLanguage>,
    #[serde(default)]
    pub(in crate::model::manifest) grammars: Vec<RawGrammar>,
    #[serde(default)]
    pub(in crate::model::manifest) language_servers: Vec<RawLanguageServer>,
    /// API 0.13.
    #[serde(default)]
    pub(in crate::model::manifest) debug_adapters: Vec<RawDebugAdapter>,
    #[serde(default)]
    pub(in crate::model::manifest) themes: Vec<ThemeSpec>,
    #[serde(default)]
    pub(in crate::model::manifest) icon_themes: Vec<IconThemeSpec>,
    /// API 0.5.
    #[serde(default)]
    pub(in crate::model::manifest) service: bool,
    /// API 0.5.
    #[serde(default)]
    pub(in crate::model::manifest) helpers: Vec<HelperSpec>,
    /// API 0.5.
    #[serde(default)]
    pub(in crate::model::manifest) tools: Vec<ClaudeToolSpec>,
    /// API 0.6.
    #[serde(default)]
    pub(in crate::model::manifest) claude_actions: Vec<ClaudeActionSpec>,
    /// API 0.7 (preferred over `[[claude-actions]]`).
    #[serde(default)]
    pub(in crate::model::manifest) agent_actions: Vec<ClaudeActionSpec>,
    /// API 0.6.
    #[serde(default)]
    pub(in crate::model::manifest) task_source: bool,
    /// API 0.8.
    #[serde(default)]
    pub(in crate::model::manifest) triggers: Vec<TriggerSpec>,
    /// API 0.12.
    #[serde(default)]
    pub(in crate::model::manifest) keep_secrets: bool,
}
