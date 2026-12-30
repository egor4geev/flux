use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde_json::Value;

use crate::model::settings::{
    AgentsSettings, AppearanceSettings, ClaudeSettings, EditorSettings, FileError,
    LandscapeSettings, MarkdownLayout, PanelsSettings, ProjectSettings, UpdatePreference,
    UpdateSettings, WelcomeSettings,
};
use crate::notification_center::Display;

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// Whose profile the file is (`profile`): at least this Flux's, a newer one's as it was.
    pub(in crate::model::settings) profile: u64,
    /// Install a missing language server when a file needs it.
    pub auto_install_servers: bool,
    /// How Update Project brings the incoming commits into the current branch.
    pub update_method: UpdatePreference,
    /// The log shows the tree of branches beside the commits.
    pub log_branches: bool,
    /// The changed files of a commit, a comparison and a stash stand under their folders.
    pub group_changed_files: bool,
    /// Notifications: cards off for every group (the journal still gets everything).
    pub do_not_disturb: bool,
    /// How each notification group is shown, by group key ("git", "plugin:claude"); a group not
    /// here has its default.
    pub notification_displays: BTreeMap<String, Display>,
    /// Ask before terminating a command that runs in a terminal being closed ("Don't ask again"
    /// turns it off).
    pub confirm_terminate: bool,
    pub share_usage: bool,
    /// Keep a missing key distinct from an explicit opt-out across build channels.
    pub share_usage_explicit: bool,
    /// Plugins the user turned off, by id (`plugins.disabled`); the rest are on.
    pub disabled_plugins: BTreeSet<String>,
    /// Folders of plugins under development (`plugins.dev`).
    pub dev_plugins: Vec<PathBuf>,
    /// The values of plugins' settings the user changed, by plugin id (`plugins.settings`); the
    /// rest have the manifest's defaults.
    pub plugin_values: BTreeMap<String, serde_json::Map<String, Value>>,
    /// Per-plugin confirmation overrides for `write` agent tools (`plugins.confirm_tools`), keyed
    /// by plugin id then manifest tool name. Missing entries default to `true` (ask before acting).
    pub confirm_plugin_tools: BTreeMap<String, BTreeMap<String, bool>>,
    /// Claude Code (`claude`): the chat's defaults.
    pub claude: ClaudeSettings,
    /// Settings → Appearance (stage 8.3): the theme, the file icons, the interface language.
    pub appearance: AppearanceSettings,
    /// The landscapes behind the start page and the empty screens (`landscape`, release 0.10.0).
    pub landscape: LandscapeSettings,
    /// The panels, the strips and the status bar (`panels`, release 0.10.0).
    pub panels: PanelsSettings,
    /// Look for updates of the installed plugins in the catalog when Flux starts
    /// (`plugins.check_updates`).
    pub check_plugin_updates: bool,
    /// Kinds of files whose plugin suggestion the user ignored ("*.rs", "Dockerfile";
    /// `plugins.ignored_suggestions`).
    pub ignored_suggestions: BTreeSet<String>,
    /// Settings → System → Projects (part 10.1): where another project opens, reopening the
    /// projects on startup.
    pub projects: ProjectSettings,
    /// How a Markdown file opens (part 10.4): the text, the text and its preview side by side, or
    /// the preview; the layout chosen last becomes the default (`markdown.layout`).
    pub markdown_layout: MarkdownLayout,
    /// Settings → Editor (part 10.5): soft wraps (`editor`).
    pub editor: EditorSettings,
    /// The welcome guide (part 10.7): What's New after an update (`welcome`).
    pub welcome: WelcomeSettings,
    /// Settings → Updates (part 10.8): checking for new versions of Flux and their channel
    /// (`updates`).
    pub updates: UpdateSettings,
    /// Settings → Memory (release 0.9.0): Flux's memory shown in every window's status bar
    /// (`memory.status_bar`); on in a new profile, as it was in one of 0.9.0.
    pub memory_in_status_bar: bool,
    /// Settings → Boards (release 0.12.0): the sites the user always allows are kept in one list for
    /// every board (`boards.shared_sites`); off, each board has a list of its own.
    pub shared_board_sites: bool,
    /// The user's settings of language servers (part 10.5), by server name, as written in
    /// `settings.json` (`lsp`): `settings`, `initialization_options`, the command and its arguments
    /// over what the language plugin brings (`lsp::settings`).
    pub lsp: serde_json::Map<String, Value>,
    /// Multi-agent settings (`agents` in `settings.json`): default agent ID and per-agent
    /// overrides (path, model, effort, mode, country check, proxy, agent-specific custom keys).
    pub agents: AgentsSettings,
    /// Keys of the file this Flux doesn't know (a newer Flux's, the user's own), kept as written
    /// (part 10.5): top-level keys, and keys inside the objects Flux reads, however deep
    /// (`panels.tools.…`). The file is written from the struct, which would lose them.
    pub(in crate::model::settings) unknown: serde_json::Map<String, Value>,
    /// What is wrong with the file while it can't be read (broken JSON): Flux keeps the settings it
    /// has and doesn't write the file until it is fixed (part 10.5).
    pub(in crate::model::settings) error: Option<FileError>,
    /// Where the settings are saved; `None` — kept in memory only.
    pub(in crate::model::settings) path: Option<PathBuf>,
}
