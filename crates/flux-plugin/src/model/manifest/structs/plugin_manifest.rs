use crate::api::{DebugAdapterSpec, LanguageServerSpec, NotificationDisplay};
use crate::model::manifest::{
    ClaudeActionSpec, ClaudeToolSpec, CommandSpec, GrammarSpec, HelperSpec, IconThemeSpec,
    LanguageSpec, MenuSpec, Permissions, SettingSpec, StatusItemSpec, ThemeSpec, ToolWindowSpec,
    TriggerSpec,
};

#[derive(Debug, Clone, PartialEq)]
pub struct Manifest {
    /// Lowercase words of letters and digits joined by dots or dashes: `flux.todo`,
    /// `someone.hello-world`. The key of the plugin everywhere: its folder, its settings, its
    /// notification group.
    pub id: String,
    pub name: String,
    pub version: String,
    /// The plugin API version it is built for (`"0.3"`); Flux runs the ones of
    /// [`crate::SUPPORTED_API_VERSIONS`], and a component must be built for the one it names.
    pub api: String,
    pub authors: Vec<String>,
    pub description: String,
    pub repository: Option<String>,
    /// An SVG in the plugin's folder, for the manager.
    pub icon: Option<String>,
    /// The component, relative to the plugin's folder; none — a plugin without code.
    pub wasm: Option<String>,
    pub permissions: Permissions,
    /// The default display of the plugin's notification group (Settings → Notifications).
    pub notifications: NotificationDisplay,
    pub commands: Vec<CommandSpec>,
    pub tool_windows: Vec<ToolWindowSpec>,
    pub status_items: Vec<StatusItemSpec>,
    pub settings: Vec<SettingSpec>,
    /// Items of the context menus that run the plugin's commands.
    pub menus: Vec<MenuSpec>,
    /// Languages: file types with a grammar and a highlighting query (stage 8.3).
    pub languages: Vec<LanguageSpec>,
    /// The tree-sitter grammars of the languages.
    pub grammars: Vec<GrammarSpec>,
    /// Language servers and how Flux installs them.
    pub language_servers: Vec<LanguageServerSpec>,
    /// Debug adapters and how Flux installs them (API 0.13).
    pub debug_adapters: Vec<DebugAdapterSpec>,
    /// Color themes: files in the plugin's folder.
    pub themes: Vec<ThemeSpec>,
    /// Sets of file icons: files in the plugin's folder.
    pub icon_themes: Vec<IconThemeSpec>,
    /// One more instance of the plugin for the whole app, next to the windows' (API 0.5): its
    /// service (the WIT's `service` interface).
    pub service: bool,
    /// The plugin's own programs, downloaded by Flux for the computer's platform (API 0.5).
    pub helpers: Vec<HelperSpec>,
    /// Tools for Claude, in Flux's MCP server (API 0.5).
    pub tools: Vec<ClaudeToolSpec>,
    /// Actions at a session in the pult (API 0.6, `[[claude-actions]]`): «Продолжить в Telegram».
    /// The choice comes to the plugin's watching instances as `claude-action`.
    pub claude_actions: Vec<ClaudeActionSpec>,
    /// The plugin gives Flux the user's tasks (API 0.6, `task-source = true`): other plugins ask
    /// for them with `tasks.find`, the query comes to it as `task-query`.
    pub task_source: bool,
    /// Automation triggers declared by the plugin (API 0.8, `[[triggers]]`).
    pub triggers: Vec<TriggerSpec>,
    /// The plugin's secrets outlive it, as its data does (API 0.12, `keep-secrets = true`): the
    /// data can't be read without them.
    pub keep_secrets: bool,
}
