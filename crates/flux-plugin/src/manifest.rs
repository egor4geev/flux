//! The manifest, `flux-plugin.toml` in the plugin's folder: who the plugin is, what it may do and
//! what it adds to the window. Flux reads it before running any of the plugin's code: the manager
//! shows it, the install question lists its permissions, the palette its commands.
//!
//! ```toml
//! id = "flux.todo"
//! name = "TODO"
//! version = "0.1.0"
//! api = "0.3"
//! authors = ["Egor Ageev"]
//! description = "TODO and FIXME comments of the project in a tool window."
//! icon = "icons/todo.svg"
//! wasm = "todo.wasm"
//!
//! [permissions]
//! project = "read"
//! network = ["api.github.com"]
//! processes = ["git"]
//!
//! [[commands]]
//! id = "refresh"
//! title = "Refresh"
//! keys = "alt-cmd-shift-t"
//!
//! [[tool-windows]]
//! id = "todo"
//! title = "TODO"
//! icon = "icons/todo.svg"
//!
//! [[menus]]
//! command = "refresh"
//! location = "tree"
//! when = "folder"
//!
//! [[settings]]
//! key = "patterns"
//! title = "Patterns"
//! type = "string-list"
//! default = ["\\bTODO\\b", "\\bFIXME\\b"]
//! ```
//!
//! API 0.3 adds settings that aren't values — `type = "secret"` (a token kept encrypted),
//! `"button"` (`command`, `argument`), `"status"` (a line the plugin writes), `"section"` (a
//! heading) — commands only buttons and notifications run (`palette = false`), and the `claude`
//! permission.
//!
//! Declarative contributions (stage 8.3) need no code: a language with its tree-sitter grammar and
//! highlighting query, a language server and how Flux installs it, a color theme, a set of file
//! icons. API 0.4 adds a language's `injections` (the languages embedded in its files: a
//! tree-sitter injections query) and `file-patterns` (globs over file names: `.env.*`), and a
//! language server's `secondary` (a helper that is never a file's main server) and `activation`
//! (the files or npm dependencies a project needs for the server to start).
//!
//! ```toml
//! [[languages]]
//! id = "rust"
//! name = "Rust"
//! extensions = ["rs"]
//! aliases = ["rs"]
//! grammar = "rust"
//! highlights = "languages/rust/highlights.scm"
//! icon = "icons/rust.svg"
//! icon-color = "orange"
//!
//! [[grammars]]
//! id = "rust"
//! wasm = "grammars/rust.wasm"
//!
//! [[language-servers]]
//! id = "rust-analyzer"
//! command = "rust-analyzer"
//! languages = ["rust"]
//! install = { rustup = "rust-analyzer", fallback = { github = "rust-lang/rust-analyzer", asset = "rust-analyzer-{arch}-apple-darwin.gz", bin = "rust-analyzer" } }
//!
//! [[themes]]
//! file = "themes/flux-night.toml"
//!
//! [[icon-themes]]
//! file = "icon-themes/flux.toml"
//! ```

use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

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
}

/// Who authored events emitted by a declared trigger (API 0.8).
/// Enforced by Flux in `automation.emit` so a trigger declared `other-person` can never spoof
/// `author` to unlock full autonomy.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TriggerSourceSpec {
    /// Fail-closed default: events carry text written by another person.
    #[default]
    OtherPerson,
    /// Events always come from the Flux user themselves.
    Author,
    /// Internal / timer / system events.
    System,
    /// Events may carry either user or other-person text; Flux honors the plugin's per-event source.
    Mixed,
}

/// An automation trigger declared in `flux-plugin.toml` (`[[triggers]]`, API 0.8).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct TriggerSpec {
    /// Lowercase letters, digits, dashes, or underscores: "new-message", "summoned".
    pub id: String,
    /// Display title (translated by the plugin's locales).
    pub title: String,
    /// Short description shown in the Automations builder (translated by the plugin's locales).
    #[serde(default)]
    pub description: String,
    /// Named icon or SVG in the plugin's folder; none — the plugin's icon.
    pub icon: Option<String>,
    /// Author/foreign-text source policy enforced by Flux (defaults to `other-person`).
    #[serde(default)]
    pub source: TriggerSourceSpec,
    /// Optional JSON schema file in the plugin's folder describing trigger node settings.
    pub settings_schema: Option<String>,
    /// Optional JSON schema file in the plugin's folder describing emitted payload fields.
    pub payload_schema: Option<String>,
    /// The payload field that holds the event's target, the same value as its `origin-target`
    /// (API 0.9): `"chat"`. Flux's picker binds a flow to chosen targets by writing
    /// `settings.filter[<target-field>]`.
    pub target_field: Option<String>,
    /// The picker's label (API 0.9, translated by the plugin's locales): "Chat".
    pub target_title: Option<String>,
}

/// An action at a Claude session in the pult (API 0.6, `[[claude-actions]]`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct ClaudeActionSpec {
    /// Lowercase letters, digits and dashes: "telegram".
    pub id: String,
    /// For people (translated by the plugin's locales): "Continue in Telegram".
    pub title: String,
    /// A named icon, as in tool windows; none — the plugin's.
    pub icon: Option<String>,
}

/// One of the plugin's own programs (API 0.5, `[[helpers]]`): Flux downloads the file of the
/// computer's platform, checks its SHA-256 and keeps it apart from the plugin's folder (an update
/// replaces that folder); `process.helper(<name>)` gives its path, which `process.spawn` runs
/// without the `processes` permission.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct HelperSpec {
    /// Lowercase letters, digits and dashes: "fluxgram-helper". On Windows the file is
    /// `<name>.exe`.
    pub name: String,
    /// The file of each platform Flux runs on, by [`HELPER_PLATFORMS`]: "macos-aarch64",
    /// "macos-x86_64", "windows-x86_64", "windows-aarch64".
    pub platforms: BTreeMap<String, HelperFile>,
}

/// The file of a helper for one platform.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct HelperFile {
    /// An `https` address; a file ending in `.gz` is unpacked after the check.
    pub url: String,
    /// The SHA-256 of the file at the address (before unpacking), lowercase hex.
    pub sha256: String,
}

/// The platforms a helper names its files by.
pub const HELPER_PLATFORMS: &[&str] = &[
    "macos-aarch64",
    "macos-x86_64",
    "windows-x86_64",
    "windows-aarch64",
];

/// The platform of this build of Flux, as [`HELPER_PLATFORMS`] names it; none — one helpers have
/// no files for.
pub fn helper_platform() -> Option<&'static str> {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Some("macos-aarch64")
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        Some("macos-x86_64")
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        Some("windows-x86_64")
    } else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
        Some("windows-aarch64")
    } else {
        None
    }
}

/// A tool for Claude (API 0.5, `[[tools]]`): Flux adds it to its MCP server `flux`, and a call
/// comes to the plugin's instance of the session's window as `tool-called`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct ClaudeToolSpec {
    /// Lowercase letters, digits and `_`, up to 40: "read_chat". Claude sees it with the plugin's
    /// prefix (`mcp__flux__fluxgram_read_chat`).
    pub name: String,
    /// For people (translated by the plugin's locales): the step in Claude's chat, the install
    /// question — "Read a chat".
    pub title: String,
    /// For Claude, in English: what the tool does, when to use it, what it returns.
    pub description: String,
    /// The JSON schema of the arguments: a file in the plugin's folder; none — no arguments.
    pub schema: Option<String>,
    /// The tool changes something (sends a message): the plugin asks the user with its card
    /// (`tools.confirm`) before it acts.
    #[serde(default)]
    pub write: bool,
    /// Name of the JSON argument carrying the destination/target identifier (API 0.8, e.g.
    /// `"chat"` or `"key"`). Used by Flux to pin read tools in tainted automation sessions and
    /// verify outbound write targets.
    #[serde(default)]
    pub target_arg: Option<String>,
    /// Whether this tool returns text authored by another person (API 0.8). Fails closed:
    /// `None` defaults to `true` for read tools (`!write`) and `false` for write tools.
    #[serde(default)]
    pub foreign_text: Option<bool>,
}

impl ClaudeToolSpec {
    /// Fail-closed foreign-text classification: plugin read tools taint automation runs unless
    /// explicitly declared `foreign-text = false`.
    pub fn is_foreign_text(&self) -> bool {
        self.foreign_text.unwrap_or(!self.write)
    }
}

/// What a plugin may do beyond its own folder and the API's notifications, questions and windows.
/// The install question lists them; the sandbox and the API enforce them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Permissions {
    /// The project's files through the file system, and what the API tells about them: the
    /// search, Git, the problems, the answers to proposals.
    pub project: ProjectAccess,
    /// The hosts the plugin may send requests to, lowercase: "api.example.com", "*.example.com"
    /// (the domain and its subdomains), "localhost" (with 127.0.0.1 and ::1), "*" (any).
    pub network: Vec<String>,
    /// A server of its own on 127.0.0.1.
    pub server: bool,
    /// The programs the plugin may run, by name ("git"), or "*" — any.
    pub processes: Vec<String>,
    /// Terminal tabs the plugin may open and type into.
    pub terminal: bool,
    /// Folders outside the project, open to the plugin through the file system.
    pub folders: Vec<FolderPermission>,
    /// Claude Code sessions the plugin opens with its own context and requests (API 0.3): they
    /// run with the rights the user gave Claude Code.
    pub claude: bool,
    /// Every Claude session of Flux, for remote work (API 0.6, `claude-remote`): the plugin reads
    /// them, writes to them, answers Claude's questions and permissions, rolls turns back. The
    /// install question warns about it.
    pub claude_remote: bool,
    /// The user's tasks other plugins give Flux (API 0.6, `tasks`): `tasks.find`.
    pub tasks: bool,
    /// Remote inspection and control of Flux automations (API 0.8, `automations`): list/toggle
    /// flows, kill switch, resolve approvals, process/dismiss digest.
    pub automations: bool,
}

impl Permissions {
    /// Nothing beyond what every plugin may do.
    pub fn is_empty(&self) -> bool {
        self.project == ProjectAccess::None
            && self.network.is_empty()
            && !self.server
            && self.processes.is_empty()
            && !self.terminal
            && self.folders.is_empty()
            && !self.claude
            && !self.claude_remote
            && !self.tasks
            && !self.automations
    }

    /// Whether a request may go to `host`: a name or an IP address, without the port (IPv6 with
    /// or without brackets).
    pub fn allows_host(&self, host: &str) -> bool {
        let host = host
            .trim_start_matches('[')
            .trim_end_matches(']')
            .trim_end_matches('.')
            .to_ascii_lowercase();
        self.network.iter().any(|allowed| match allowed.as_str() {
            "*" => true,
            "localhost" => matches!(host.as_str(), "localhost" | "127.0.0.1" | "::1"),
            pattern => match pattern.strip_prefix("*.") {
                Some(domain) => {
                    host == domain
                        || host
                            .strip_suffix(domain)
                            .is_some_and(|sub| sub.ends_with('.'))
                }
                None => host == pattern,
            },
        })
    }

    /// Any host at all.
    pub fn any_host(&self) -> bool {
        self.network.iter().any(|host| host == "*")
    }

    /// Whether the plugin may run `program`: a name looked up in `PATH`, or a path — its file
    /// name is what the manifest lists.
    pub fn allows_program(&self, program: &str) -> bool {
        let name = Path::new(program)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        !name.is_empty()
            && self
                .processes
                .iter()
                .any(|allowed| allowed == "*" || *allowed == name)
    }

    /// Any program at all.
    pub fn any_program(&self) -> bool {
        self.processes.iter().any(|program| program == "*")
    }
}

/// A folder outside the project the plugin may read or write.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FolderPermission {
    /// As the manifest says it: "~/.config/gh" (in the home folder) or an absolute path.
    pub path: String,
    #[serde(default)]
    pub access: FolderAccess,
}

impl FolderPermission {
    /// The folder's absolute path: "~" is the home folder. On Windows in its separators:
    /// "~/.config/gh" is `C:\Users\me\.config\gh`.
    pub fn resolve(&self, home: &Path) -> PathBuf {
        self.resolve_in(home, flux_platform::PathStyle::NATIVE)
    }

    fn resolve_in(&self, home: &Path, style: flux_platform::PathStyle) -> PathBuf {
        let separator = |c| style.is_separator(c);
        match self.path.strip_prefix('~') {
            Some(rest) => home.join(style.native(rest.trim_start_matches(separator)).as_ref()),
            None => PathBuf::from(style.native(&self.path).as_ref()),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FolderAccess {
    #[default]
    Read,
    Write,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProjectAccess {
    #[default]
    None,
    Read,
    Write,
}

/// How the plugin's notifications show by default (the user changes it in Settings →
/// Notifications).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NotificationDisplay {
    /// A card that goes away by itself.
    #[default]
    Balloon,
    /// A card that stays until closed.
    Sticky,
    /// The Notifications window only.
    Log,
    Hidden,
}

/// A command: the palette shows «category: title», keys run it, and it comes to the plugin's
/// `run-command`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct CommandSpec {
    pub id: String,
    pub title: String,
    /// The palette's chip; the plugin's name by default.
    pub category: Option<String>,
    /// A default shortcut in gpui's notation (`alt-cmd-shift-t`); a key Flux already uses is not
    /// taken.
    pub keys: Option<String>,
    /// Shown in the command palette (API 0.3: `palette = false` for a command only a
    /// notification's action, a settings button or a status bar item runs).
    #[serde(default = "shown")]
    pub palette: bool,
}

fn shown() -> bool {
    true
}

/// A tool window in the island on the right, opened by its icon in the launchpad — or, API 0.3,
/// a tab among the editor's tabs (`location = "editor"`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct ToolWindowSpec {
    pub id: String,
    pub title: String,
    /// A monochrome 16×16 SVG in the plugin's folder; a puzzle piece by default.
    pub icon: Option<String>,
    /// A default shortcut that opens and closes the window.
    pub keys: Option<String>,
    /// Where the window opens (API 0.3).
    #[serde(default)]
    pub location: ToolWindowLocation,
    /// A tab per key (API 0.5, `location = "editor"` only): `ui.open-tab(<id>, <key>, …)` opens
    /// the tab `<id>/<key>` — a chat. The palette and the keys don't open such a window.
    #[serde(default)]
    pub tabs: bool,
}

/// Where a plugin's window opens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolWindowLocation {
    /// The island on the right, with an icon in the launchpad.
    #[default]
    Island,
    /// A tab among the editor's tabs, without a launchpad icon — something wide: a board, a
    /// preview. `ui.show` opens it (or brings it forward), `ui.hide` and the user close it; the
    /// palette and the window's keys open it too.
    Editor,
    /// The island on the left (API 0.5), in place of the project tree, with an icon among the
    /// launchpad's tools at the top: a list to work from — the chats.
    Left,
    /// A dialog in the middle of the Flux window, over everything — the settings too (API 0.5):
    /// a sign-in, a few steps of a setup. No launchpad icon; `ui.show` opens it, `ui.hide`, Esc
    /// and its × close it (`tool-window-hidden`).
    Dialog,
    /// A block of the plugin's page in Settings, above the manifest's settings (API 0.5): the
    /// title is its heading, the view its content at its own height — a list the plugin keeps
    /// itself (the accounts). No launchpad icon; the page shows it.
    Settings,
}

/// An item of a context menu: runs one of the plugin's commands on what the menu was opened on
/// (the command's context says what).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct MenuSpec {
    /// One of the plugin's `[[commands]]`: its title is the item's label.
    pub command: String,
    pub location: MenuLocation,
    /// Shown only then; always by default.
    pub when: Option<MenuWhen>,
}

/// Which context menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MenuLocation {
    /// The editor's (the right button over the text, ⇧F10).
    Editor,
    /// The project tree's.
    Tree,
    /// A tab's.
    Tab,
}

/// When a menu item shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MenuWhen {
    /// The editor has a selection.
    Selection,
    /// The menu is on a file (the tree, a tab).
    File,
    /// The menu is on a folder (the tree).
    Folder,
}

/// An item of the status bar; the plugin sets its text.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct StatusItemSpec {
    pub id: String,
}

/// A language (stage 8.3): which files are of it, its grammar and its highlighting query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageSpec {
    /// The key Flux knows the language by: "rust", "typescript", "tsx". Lowercase letters,
    /// digits, `-`, `_`, `+`, `#`. Also a name of code fences.
    pub id: String,
    /// The name people read: "Rust".
    pub name: String,
    /// Extensions without the dot, in lowercase ("rs"); a file matches in any case.
    pub extensions: Vec<String>,
    /// Exact file names ("Cargo.lock", ".bashrc").
    pub file_names: Vec<String>,
    /// Patterns of file names (API 0.4): `*` any run of characters, `?` one, `[…]` one of a set;
    /// ".env.*", "*.component.html". Exact names win over them, they win over extensions.
    pub file_patterns: Vec<String>,
    /// More names of code fences: "rs", "py".
    pub aliases: Vec<String>,
    /// The id of one of the plugin's `[[grammars]]`.
    pub grammar: String,
    /// Highlighting query files in the plugin's folder, concatenated in this order.
    pub highlights: Vec<String>,
    /// Injections query files (API 0.4), concatenated in this order: which nodes hold text of
    /// another language.
    pub injections: Vec<String>,
    pub precedence: QueryPrecedence,
    /// The language id language servers know it by (`textDocument/didOpen`): "typescriptreact";
    /// the id by default.
    pub lsp_id: Option<String>,
    /// The icon of the language's files: a monochrome 16×16 SVG in the plugin's folder, drawn when
    /// the icon theme has none for these files.
    pub icon: Option<String>,
    /// The icon's color: a shade of the theme's palette ("orange", "blue", "text-muted"…) or
    /// "#rrggbb".
    pub icon_color: Option<String>,
}

impl LanguageSpec {
    /// The language id for language servers.
    pub fn lsp_id(&self) -> &str {
        self.lsp_id.as_deref().unwrap_or(&self.id)
    }
}

/// Which pattern wins when patterns of the highlighting query capture the same text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QueryPrecedence {
    /// The later one: queries written for tree-sitter-highlight 0.21 and later.
    #[default]
    LastPattern,
    /// The earlier one: older queries, with special cases before generic ones.
    FirstPattern,
}

/// A tree-sitter grammar: compiled to WebAssembly and shipped with the plugin, or compiled into
/// Flux.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrammarSpec {
    /// The id `[[languages]]` name it by.
    pub id: String,
    pub source: GrammarSourceSpec,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GrammarSourceSpec {
    /// A `.wasm` in the plugin's folder (`tree-sitter build --wasm`). `symbol` is the grammar's
    /// own name: the module exports `tree_sitter_<symbol>`.
    Wasm { path: String, symbol: String },
    /// A grammar compiled into Flux, by name: only Flux's bundled plugins have them.
    Builtin(String),
}

/// A language server: the program, the files it serves, its settings, and how Flux installs it
/// when it isn't on the machine.
#[derive(Debug, Clone, PartialEq)]
pub struct LanguageServerSpec {
    /// The server's name, also its key: "rust-analyzer" (its folder among installed servers, its
    /// row in Settings → Language Servers).
    pub id: String,
    pub command: String,
    pub args: Vec<String>,
    /// The languages whose files it serves (by language id, of any plugin).
    pub languages: Vec<String>,
    /// Instead of the languages' files: these extensions and file names. A server that serves
    /// only some of a language's files (bash-language-server: not `.zsh`).
    pub extensions: Vec<String>,
    pub file_names: Vec<String>,
    /// `initializationOptions` of `initialize`.
    pub initialization_options: Option<Value>,
    /// Answers to `workspace/configuration`, by section.
    pub settings: Option<Value>,
    pub install: Option<InstallSpec>,
    /// API 0.4: a helper next to a language's own server (a linter, a framework's classes) — never
    /// a file's main server, whatever the plugins' order.
    pub secondary: bool,
    /// API 0.4: the server starts for a project only if this finds it there; `None` — always.
    pub activation: Option<ActivationSpec>,
}

/// When a language server is wanted in a project (API 0.4 `activation`): one of `files` is in the
/// project's root or in the folder of the nearest `package.json` above the file, or one of
/// `dependencies` is among that `package.json`'s `dependencies`, `devDependencies` or
/// `peerDependencies`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ActivationSpec {
    /// Patterns of file names, as `file-patterns` (`eslint.config.*`, `.eslintrc*`); no braces.
    pub files: Vec<String>,
    /// npm package names; `*`, `?`, `[…]` match within a part (`@tailwindcss/*`).
    pub dependencies: Vec<String>,
}

/// How Flux installs a language server that isn't on the machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallSpec {
    /// npm packages (the server first, then what it needs), with a Node.js of Flux's own;
    /// `bin` — the executable in `node_modules/.bin`. `{ npm = ["pyright"], bin = "pyright-langserver" }`.
    Npm { packages: Vec<String>, bin: String },
    /// A binary from the latest GitHub release of `repo`; `asset` with `{arch}` (`aarch64`,
    /// `x86_64`) and `{tag}`; `bin` — its name inside an archive.
    /// `{ github = "astral-sh/ruff", asset = "ruff-{arch}-apple-darwin.tar.gz", bin = "ruff" }`.
    GitHub {
        repo: String,
        asset: String,
        bin: String,
    },
    /// `go install <package>@latest`. `{ go = "golang.org/x/tools/gopls", bin = "gopls" }`.
    Go { package: String, bin: String },
    /// `rustup component add <component>`, otherwise `fallback`.
    Rustup {
        component: String,
        fallback: Box<InstallSpec>,
    },
}

/// A color theme: a file in the plugin's folder (its format — `docs/themes.md`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct ThemeSpec {
    pub file: String,
}

/// A set of file icons: a file in the plugin's folder (its format — `docs/icon-themes.md`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct IconThemeSpec {
    pub file: String,
}

/// A setting of the plugin: Settings → the plugin shows a form of them.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingSpec {
    pub key: String,
    pub title: String,
    pub description: Option<String>,
    pub kind: SettingKind,
    /// The value until the user changes it, as JSON.
    pub default: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SettingKind {
    /// A switch.
    Bool,
    /// A text field.
    String,
    /// A number field.
    Integer { min: Option<i64>, max: Option<i64> },
    /// One of the options.
    Choice(Vec<ChoiceOption>),
    /// A list of strings, a row each.
    StringList,
    /// A token or a password (API 0.3): a masked field whose value Flux keeps encrypted — the
    /// plugin's secret named by the setting's key (`secrets.get`) — never in `settings.json`. No
    /// default.
    Secret,
    /// A button (API 0.3) that runs one of the plugin's commands, with `argument` in the
    /// command's context: "Sign In…", "Check Connection". It has no value.
    Button {
        command: String,
        argument: Option<String>,
    },
    /// A line the plugin writes (API 0.3, `settings.set-status`): "Signed in as …". The default
    /// is its text until the plugin writes one. It has no value.
    Status,
    /// A heading (API 0.3) that starts a group of the settings below it, with the description
    /// under it. It has no value.
    Section,
    /// Several lines of text (API 0.3): a prompt, a template.
    Text,
    /// A list of records with the same fields (API 0.3), a card each, added, removed and moved by
    /// the user: the plugin's own actions (a name, a prompt, a mode). The value is a list of
    /// objects by the fields' keys; a missing key — the field's default.
    Records(Vec<RecordField>),
}

/// A field of a `records` setting.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordField {
    pub key: String,
    pub title: String,
    pub kind: RecordFieldKind,
    /// A new record's value.
    pub default: Value,
}

/// What a field of a record holds.
#[derive(Debug, Clone, PartialEq)]
pub enum RecordFieldKind {
    /// A line of text.
    String,
    /// Several lines.
    Text,
    /// A switch.
    Bool,
    /// One of the options.
    Choice(Vec<ChoiceOption>),
    /// A coding agent id (`""` = default agent, or `"claude"`, `"gemini"`, …; API 0.7).
    Agent,
}

impl RecordFieldKind {
    /// Whether `value` is one the field can have.
    pub fn fits(&self, value: &Value) -> bool {
        match self {
            RecordFieldKind::String | RecordFieldKind::Text | RecordFieldKind::Agent => {
                value.is_string()
            }
            RecordFieldKind::Bool => value.is_boolean(),
            RecordFieldKind::Choice(options) => value
                .as_str()
                .is_some_and(|value| options.iter().any(|option| option.value == value)),
        }
    }
}

/// Whether `value` is a list of records of `fields`: objects whose keys are the fields' and whose
/// values fit them.
fn records_fit(fields: &[RecordField], value: &Value) -> bool {
    value.as_array().is_some_and(|records| {
        records.iter().all(|record| {
            record.as_object().is_some_and(|record| {
                record.iter().all(|(key, value)| {
                    fields
                        .iter()
                        .find(|field| field.key == *key)
                        .is_some_and(|field| field.kind.fits(value))
                })
            })
        })
    })
}

impl SettingKind {
    /// The setting has a value in `settings.json` (`settings.get`, `settings.set`): not a secret,
    /// a button, a status or a section.
    pub fn has_value(&self) -> bool {
        matches!(
            self,
            SettingKind::Bool
                | SettingKind::String
                | SettingKind::Integer { .. }
                | SettingKind::Choice(_)
                | SettingKind::StringList
                | SettingKind::Text
                | SettingKind::Records(_)
        )
    }
}

impl SettingSpec {
    /// Whether `value` is one the setting can have, as the Settings page checks what's typed: a
    /// switch takes true or false, a text field a string, a number a whole number within its
    /// range, a choice one of its options' values, a list strings. The error says what it should
    /// be.
    pub fn check_value(&self, value: &Value) -> Result<(), String> {
        let fits = match &self.kind {
            SettingKind::Bool => value.is_boolean(),
            SettingKind::String => value.is_string(),
            SettingKind::Integer { min, max } => value
                .as_i64()
                .is_some_and(|n| min.is_none_or(|min| n >= min) && max.is_none_or(|max| n <= max)),
            SettingKind::Choice(options) => value
                .as_str()
                .is_some_and(|value| options.iter().any(|option| option.value == value)),
            SettingKind::StringList => value
                .as_array()
                .is_some_and(|items| items.iter().all(Value::is_string)),
            SettingKind::Text => value.is_string(),
            SettingKind::Records(fields) => records_fit(fields, value),
            SettingKind::Secret
            | SettingKind::Button { .. }
            | SettingKind::Status
            | SettingKind::Section => return Err("it has no value".into()),
        };
        if fits {
            return Ok(());
        }
        Err(match &self.kind {
            SettingKind::Bool => "it must be true or false".to_string(),
            SettingKind::String | SettingKind::Text => "it must be a string".to_string(),
            SettingKind::Records(fields) => format!(
                "it must be a list of records with the fields {}",
                fields
                    .iter()
                    .map(|field| format!("\"{}\"", field.key))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            SettingKind::Integer { min, max } => match (min, max) {
                (Some(min), Some(max)) => format!("it must be a whole number from {min} to {max}"),
                (Some(min), None) => format!("it must be a whole number, at least {min}"),
                (None, Some(max)) => format!("it must be a whole number, at most {max}"),
                (None, None) => "it must be a whole number".to_string(),
            },
            SettingKind::Choice(options) => format!(
                "it must be one of {}",
                options
                    .iter()
                    .map(|option| format!("\"{}\"", option.value))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            _ => "it must be a list of strings".to_string(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChoiceOption {
    pub value: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestError(pub String);

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ManifestError {}

impl Manifest {
    /// Reads and checks a manifest. An API version Flux doesn't have is not an error here: the
    /// plugin is listed, and the registry says why it can't run.
    pub fn parse(text: &str) -> Result<Manifest, ManifestError> {
        let raw: RawManifest = toml::from_str(text).map_err(|err| {
            // "unknown field `homepage`, expected one of `id`, `name`, …": the list of every key
            // buries the mistake (docs/plugins.md lists the keys).
            let message = err.message();
            let message = match message.split_once(", expected one of") {
                Some((mistake, _)) if message.starts_with("unknown field") => mistake,
                _ => message,
            };
            ManifestError(message.to_string())
        })?;
        raw.check()
    }

    /// The command by its id.
    pub fn command(&self, id: &str) -> Option<&CommandSpec> {
        self.commands.iter().find(|command| command.id == id)
    }

    pub fn tool_window(&self, id: &str) -> Option<&ToolWindowSpec> {
        self.tool_windows.iter().find(|window| window.id == id)
    }

    /// The plugin has a page in Settings: settings of its own, a window drawn on that page
    /// (`location = "settings"`, API 0.5), or a `write` tool for agents (its confirmation switch
    /// lives there).
    pub fn has_settings_page(&self) -> bool {
        !self.settings.is_empty()
            || self
                .tool_windows
                .iter()
                .any(|window| window.location == ToolWindowLocation::Settings)
            || self.tools.iter().any(|tool| tool.write)
    }

    pub fn setting(&self, key: &str) -> Option<&SettingSpec> {
        self.settings.iter().find(|setting| setting.key == key)
    }

    pub fn language(&self, id: &str) -> Option<&LanguageSpec> {
        self.languages.iter().find(|language| language.id == id)
    }

    pub fn grammar(&self, id: &str) -> Option<&GrammarSpec> {
        self.grammars.iter().find(|grammar| grammar.id == id)
    }

    pub fn trigger(&self, id: &str) -> Option<&TriggerSpec> {
        self.triggers.iter().find(|trigger| trigger.id == id)
    }

    /// Whether this plugin's service instance supports handling `tool-called` directly (API 0.8+).
    /// Older service plugins (e.g. FluxGram 0.2.1 on API 0.7) only handle tools in windows.
    pub fn supports_service_tools(&self) -> bool {
        self.service && api_at_least(&self.api, 0, 8)
    }

    /// Whether the plugin is built for automations bound to its targets (API 0.9+): it may get
    /// private approvals (`flow-approval`) and resolve them itself.
    pub fn supports_chat_automations(&self) -> bool {
        api_at_least(&self.api, 0, 9)
    }

    /// The plugin adds something without code: languages, servers, themes or icons.
    pub fn has_contributions(&self) -> bool {
        !self.languages.is_empty()
            || !self.language_servers.is_empty()
            || !self.themes.is_empty()
            || !self.icon_themes.is_empty()
    }

    /// The files of the plugin's folder the manifest names (queries, grammars, themes, icons), to
    /// check they are there.
    pub fn named_files(&self) -> Vec<&str> {
        let mut files: Vec<&str> = Vec::new();
        for language in &self.languages {
            files.extend(language.highlights.iter().map(String::as_str));
            files.extend(language.injections.iter().map(String::as_str));
            files.extend(language.icon.as_deref());
        }
        for grammar in &self.grammars {
            if let GrammarSourceSpec::Wasm { path, .. } = &grammar.source {
                files.push(path);
            }
        }
        files.extend(self.themes.iter().map(|theme| theme.file.as_str()));
        files.extend(self.icon_themes.iter().map(|icons| icons.file.as_str()));
        files.extend(self.tools.iter().filter_map(|tool| tool.schema.as_deref()));
        for trigger in &self.triggers {
            files.extend(trigger.settings_schema.as_deref());
            files.extend(trigger.payload_schema.as_deref());
        }
        files
    }

    /// The helper by its name (API 0.5).
    pub fn helper(&self, name: &str) -> Option<&HelperSpec> {
        self.helpers.iter().find(|helper| helper.name == name)
    }

    /// The tool for Claude by its name (API 0.5).
    pub fn tool(&self, name: &str) -> Option<&ClaudeToolSpec> {
        self.tools.iter().find(|tool| tool.name == name)
    }
}

/// A language id: lowercase letters, digits, `-`, `_`, `+`, `#` ("c++", "c#", "objective-c").
pub fn is_valid_language_id(id: &str) -> bool {
    !id.is_empty()
        && id.chars().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '+' | '#')
        })
}

/// `flux.todo`, `someone.hello-world`: lowercase letters and digits, words joined by `.` or `-`.
pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.split(['.', '-']).all(|word| {
            !word.is_empty()
                && word
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
struct RawManifest {
    id: String,
    name: String,
    version: String,
    api: String,
    #[serde(default)]
    authors: Vec<String>,
    #[serde(default)]
    description: String,
    repository: Option<String>,
    icon: Option<String>,
    wasm: Option<String>,
    #[serde(default)]
    permissions: RawPermissions,
    #[serde(default)]
    notifications: RawNotifications,
    #[serde(default)]
    commands: Vec<CommandSpec>,
    #[serde(default)]
    tool_windows: Vec<ToolWindowSpec>,
    #[serde(default)]
    status_items: Vec<StatusItemSpec>,
    #[serde(default)]
    settings: Vec<RawSetting>,
    #[serde(default)]
    menus: Vec<MenuSpec>,
    #[serde(default)]
    languages: Vec<RawLanguage>,
    #[serde(default)]
    grammars: Vec<RawGrammar>,
    #[serde(default)]
    language_servers: Vec<RawLanguageServer>,
    #[serde(default)]
    themes: Vec<ThemeSpec>,
    #[serde(default)]
    icon_themes: Vec<IconThemeSpec>,
    /// API 0.5.
    #[serde(default)]
    service: bool,
    /// API 0.5.
    #[serde(default)]
    helpers: Vec<HelperSpec>,
    /// API 0.5.
    #[serde(default)]
    tools: Vec<ClaudeToolSpec>,
    /// API 0.6.
    #[serde(default)]
    claude_actions: Vec<ClaudeActionSpec>,
    /// API 0.7 (preferred over `[[claude-actions]]`).
    #[serde(default)]
    agent_actions: Vec<ClaudeActionSpec>,
    /// API 0.6.
    #[serde(default)]
    task_source: bool,
    /// API 0.8.
    #[serde(default)]
    triggers: Vec<TriggerSpec>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
struct RawLanguage {
    id: String,
    name: String,
    #[serde(default)]
    extensions: Vec<String>,
    #[serde(default)]
    file_names: Vec<String>,
    /// API 0.4.
    file_patterns: Option<Vec<String>>,
    #[serde(default)]
    aliases: Vec<String>,
    grammar: String,
    highlights: OneOrMany,
    /// API 0.4.
    injections: Option<OneOrMany>,
    #[serde(default)]
    precedence: QueryPrecedence,
    lsp_id: Option<String>,
    icon: Option<String>,
    icon_color: Option<String>,
}

/// A string or a list of them.
#[derive(Deserialize)]
#[serde(untagged)]
enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

impl OneOrMany {
    fn into_vec(self) -> Vec<String> {
        match self {
            OneOrMany::One(one) => vec![one],
            OneOrMany::Many(many) => many,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
struct RawGrammar {
    id: String,
    wasm: Option<String>,
    symbol: Option<String>,
    builtin: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
struct RawLanguageServer {
    id: String,
    command: String,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    languages: Vec<String>,
    #[serde(default)]
    extensions: Vec<String>,
    #[serde(default)]
    file_names: Vec<String>,
    initialization_options: Option<toml::Value>,
    settings: Option<toml::Value>,
    install: Option<RawInstall>,
    /// API 0.4.
    secondary: Option<bool>,
    /// API 0.4.
    activation: Option<RawActivation>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
struct RawActivation {
    #[serde(default)]
    files: Vec<String>,
    #[serde(default)]
    dependencies: Vec<String>,
}

/// `{ npm = […], bin = … }`, `{ github = …, asset = …, bin = … }`, `{ go = …, bin = … }`,
/// `{ rustup = …, fallback = {…} }`.
#[derive(Deserialize)]
#[serde(untagged)]
enum RawInstall {
    Npm {
        npm: Vec<String>,
        bin: String,
    },
    GitHub {
        github: String,
        asset: String,
        bin: String,
    },
    Go {
        go: String,
        bin: String,
    },
    Rustup {
        rustup: String,
        fallback: Box<RawInstall>,
    },
}

impl RawInstall {
    fn check(self) -> InstallSpec {
        match self {
            RawInstall::Npm { npm, bin } => InstallSpec::Npm { packages: npm, bin },
            RawInstall::GitHub { github, asset, bin } => InstallSpec::GitHub {
                repo: github,
                asset,
                bin,
            },
            RawInstall::Go { go, bin } => InstallSpec::Go { package: go, bin },
            RawInstall::Rustup { rustup, fallback } => InstallSpec::Rustup {
                component: rustup,
                fallback: Box::new(fallback.check()),
            },
        }
    }
}

/// A path in the plugin's folder: relative, `/`-separated, without `..`.
fn check_relative(what: &str, path: &str) -> Result<(), ManifestError> {
    let fine = !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && path.split('/').all(|part| !part.is_empty() && part != "..");
    if fine {
        Ok(())
    } else {
        Err(ManifestError(format!(
            "{what}: \"{path}\" — a path in the plugin's folder, like \"themes/dark.toml\""
        )))
    }
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
struct RawPermissions {
    #[serde(default)]
    project: ProjectAccess,
    #[serde(default)]
    network: Vec<String>,
    #[serde(default)]
    server: bool,
    #[serde(default)]
    processes: Vec<String>,
    #[serde(default)]
    terminal: bool,
    #[serde(default)]
    folders: Vec<FolderPermission>,
    #[serde(default)]
    claude: bool,
    /// API 0.7 (preferred over `claude`).
    #[serde(default)]
    agent: bool,
    /// API 0.6.
    #[serde(default)]
    claude_remote: bool,
    /// API 0.7 (preferred over `claude-remote`).
    #[serde(default)]
    agent_remote: bool,
    /// API 0.6.
    #[serde(default)]
    tasks: bool,
    /// API 0.8.
    #[serde(default)]
    automations: bool,
}

impl RawPermissions {
    fn check(self) -> Result<Permissions, ManifestError> {
        let error = |message: String| Err(ManifestError(message));
        let mut network = Vec::new();
        for host in self.network {
            let host = host.trim().to_ascii_lowercase();
            let name = host.strip_prefix("*.").unwrap_or(&host);
            let valid = host == "*"
                || (!name.is_empty()
                    && name.chars().all(|c| {
                        c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']')
                    }));
            if !valid {
                return error(format!(
                    "permissions.network: \"{host}\" — a host, like \"api.example.com\" or \
                     \"*.example.com\", without a scheme, a port or a path"
                ));
            }
            network.push(host);
        }
        for program in &self.processes {
            if program.is_empty() || program.contains('/') || program.contains(char::is_whitespace)
            {
                return error(format!(
                    "permissions.processes: \"{program}\" — a program's name, like \"git\", or \"*\""
                ));
            }
        }
        for folder in &self.folders {
            // A full path of the system counts too: `C:\Users\me\notes` on Windows.
            if !(folder.path.starts_with("~/")
                || folder.path == "~"
                || folder.path.starts_with('/')
                || flux_platform::PathStyle::NATIVE.is_absolute(&folder.path))
            {
                return error(format!(
                    "permissions.folders: \"{}\" — an absolute path or one in the home folder \
                     (\"~/.config/…\")",
                    folder.path
                ));
            }
        }
        Ok(Permissions {
            project: self.project,
            network,
            server: self.server,
            processes: self.processes,
            terminal: self.terminal,
            folders: self.folders,
            claude: self.claude || self.agent,
            claude_remote: self.claude_remote || self.agent_remote,
            tasks: self.tasks,
            automations: self.automations,
        })
    }
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
struct RawNotifications {
    #[serde(default)]
    display: NotificationDisplay,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
struct RawSetting {
    key: String,
    title: String,
    description: Option<String>,
    #[serde(rename = "type")]
    kind: String,
    default: Option<toml::Value>,
    min: Option<i64>,
    max: Option<i64>,
    #[serde(default)]
    options: Vec<ChoiceOption>,
    /// A button's command and its argument.
    command: Option<String>,
    argument: Option<String>,
    /// The fields of a `records` setting.
    #[serde(default)]
    fields: Vec<RawRecordField>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
struct RawRecordField {
    key: String,
    title: String,
    #[serde(rename = "type")]
    kind: String,
    default: Option<toml::Value>,
    #[serde(default)]
    options: Vec<ChoiceOption>,
}

impl RawRecordField {
    fn check(self, setting: &str) -> Result<RecordField, ManifestError> {
        let key = self.key;
        let error = |message: String| {
            ManifestError(format!("setting \"{setting}\", field \"{key}\": {message}"))
        };
        let kind = match self.kind.as_str() {
            "string" => RecordFieldKind::String,
            "text" => RecordFieldKind::Text,
            "bool" => RecordFieldKind::Bool,
            "agent" => RecordFieldKind::Agent,
            "choice" if self.options.is_empty() => {
                return Err(error("a choice needs options".into()));
            }
            "choice" => RecordFieldKind::Choice(self.options),
            other => {
                return Err(error(format!(
                    "unknown type \"{other}\" (string, text, bool, choice, agent)"
                )));
            }
        };
        let default = match (self.default.map(toml_to_json), &kind) {
            (Some(value), kind) if kind.fits(&value) => value,
            (Some(_), _) => return Err(error("the default doesn't fit the type".into())),
            (None, RecordFieldKind::Bool) => Value::Bool(false),
            (None, RecordFieldKind::Choice(options)) => Value::String(options[0].value.clone()),
            (None, _) => Value::String(String::new()),
        };
        Ok(RecordField {
            key,
            title: self.title,
            kind,
            default,
        })
    }
}

impl RawManifest {
    fn check(self) -> Result<Manifest, ManifestError> {
        let error = |message: String| Err(ManifestError(message));
        if !is_valid_id(&self.id) {
            return error(format!(
                "id \"{}\": lowercase letters and digits, words joined by \".\" or \"-\"",
                self.id
            ));
        }
        if self.name.trim().is_empty() {
            return error("name is empty".into());
        }
        if self.version.trim().is_empty() {
            return error("version is empty".into());
        }
        unique("command", self.commands.iter().map(|c| c.id.as_str()))?;
        unique(
            "tool window",
            self.tool_windows.iter().map(|w| w.id.as_str()),
        )?;
        unique(
            "status item",
            self.status_items.iter().map(|s| s.id.as_str()),
        )?;
        unique("setting", self.settings.iter().map(|s| s.key.as_str()))?;
        for menu in &self.menus {
            if !self
                .commands
                .iter()
                .any(|command| command.id == menu.command)
            {
                return error(format!(
                    "menus: the command \"{}\" isn't in [[commands]]",
                    menu.command
                ));
            }
            let fits = match menu.when {
                None => true,
                Some(MenuWhen::Selection) => menu.location == MenuLocation::Editor,
                Some(MenuWhen::File) => menu.location != MenuLocation::Editor,
                Some(MenuWhen::Folder) => menu.location == MenuLocation::Tree,
            };
            if !fits {
                return error(format!(
                    "menus: \"{}\" — `when` doesn't fit the location (selection: editor; file: \
                     tree, tab; folder: tree)",
                    menu.command
                ));
            }
        }
        check_api_05(&self)?;
        check_api_06(&self)?;
        check_api_07(&self)?;
        check_api_08(&self)?;
        check_api_09(&self)?;
        let permissions = self.permissions.check()?;
        let settings = self
            .settings
            .into_iter()
            .map(RawSetting::check)
            .collect::<Result<Vec<_>, _>>()?;
        for setting in &settings {
            if let SettingKind::Button { command, .. } = &setting.kind
                && !self.commands.iter().any(|known| known.id == *command)
            {
                return error(format!(
                    "setting \"{}\": the button's command \"{command}\" isn't in [[commands]]",
                    setting.key
                ));
            }
        }
        let (languages, grammars, language_servers) = check_languages(
            &self.api,
            self.languages,
            self.grammars,
            self.language_servers,
        )?;
        for theme in &self.themes {
            check_relative("themes", &theme.file)?;
        }
        for icons in &self.icon_themes {
            check_relative("icon-themes", &icons.file)?;
        }
        let mut claude_actions = self.claude_actions;
        claude_actions.extend(self.agent_actions);
        Ok(Manifest {
            id: self.id,
            name: self.name,
            version: self.version,
            api: self.api,
            authors: self.authors,
            description: self.description,
            repository: self.repository,
            icon: self.icon,
            wasm: self.wasm,
            permissions,
            notifications: self.notifications.display,
            commands: self.commands,
            tool_windows: self.tool_windows,
            status_items: self.status_items,
            settings,
            menus: self.menus,
            languages,
            grammars,
            language_servers,
            themes: self.themes,
            icon_themes: self.icon_themes,
            service: self.service,
            helpers: self.helpers,
            tools: self.tools,
            claude_actions,
            task_source: self.task_source,
            triggers: self.triggers,
        })
    }
}

/// The keys of API 0.5: the service, helpers, tools, tabs and the left island need `api = "0.5"`
/// or later; helpers and tools are checked (names, addresses, checksums, files).
fn check_api_05(raw: &RawManifest) -> Result<(), ManifestError> {
    let error = |message: String| Err(ManifestError(message));
    let api = &raw.api;
    let needs = |what: &str| {
        Err(ManifestError(format!(
            "{what} needs api = \"0.5\" or later"
        )))
    };
    if raw.service && !api_at_least(api, 0, 5) {
        return needs("service");
    }
    if !raw.helpers.is_empty() && !api_at_least(api, 0, 5) {
        return needs("[[helpers]]");
    }
    if !raw.tools.is_empty() && !api_at_least(api, 0, 5) {
        return needs("[[tools]]");
    }
    for window in &raw.tool_windows {
        let location = match window.location {
            ToolWindowLocation::Left => Some("left"),
            ToolWindowLocation::Dialog => Some("dialog"),
            ToolWindowLocation::Settings => Some("settings"),
            ToolWindowLocation::Island | ToolWindowLocation::Editor => None,
        };
        if let Some(location) = location
            && !api_at_least(api, 0, 5)
        {
            return needs(&format!("location = \"{location}\""));
        }
        if window.tabs && !api_at_least(api, 0, 5) {
            return needs("tabs");
        }
        if window.tabs && window.location != ToolWindowLocation::Editor {
            return error(format!(
                "tool window \"{}\": tabs need location = \"editor\"",
                window.id
            ));
        }
    }
    unique("helper", raw.helpers.iter().map(|h| h.name.as_str()))?;
    for helper in &raw.helpers {
        let name_ok = !helper.name.is_empty()
            && helper
                .name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !name_ok {
            return error(format!(
                "helper \"{}\": lowercase letters, digits and dashes",
                helper.name
            ));
        }
        for (platform, file) in &helper.platforms {
            if !HELPER_PLATFORMS.contains(&platform.as_str()) {
                return error(format!(
                    "helper \"{}\": unknown platform \"{platform}\" ({})",
                    helper.name,
                    HELPER_PLATFORMS.join(", ")
                ));
            }
            if !file.url.starts_with("https://") {
                return error(format!(
                    "helper \"{}\" ({platform}): the url must be https",
                    helper.name
                ));
            }
            let hex = file.sha256.len() == 64
                && file
                    .sha256
                    .chars()
                    .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c));
            if !hex {
                return error(format!(
                    "helper \"{}\" ({platform}): sha256 is 64 lowercase hex digits",
                    helper.name
                ));
            }
        }
    }
    unique("tool", raw.tools.iter().map(|t| t.name.as_str()))?;
    for tool in &raw.tools {
        let name_ok = !tool.name.is_empty()
            && tool.name.len() <= 40
            && tool
                .name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if !name_ok {
            return error(format!(
                "tool \"{}\": lowercase letters, digits and _, up to 40",
                tool.name
            ));
        }
        if tool.description.trim().is_empty() {
            return error(format!("tool \"{}\": the description is empty", tool.name));
        }
        if let Some(schema) = &tool.schema {
            check_relative("tools", schema)?;
        }
    }
    Ok(())
}

/// The keys of API 0.6: Claude for remote work (`claude-remote`), tasks between plugins (`tasks`,
/// `task-source`) and the actions at a session in the pult (`[[claude-actions]]`) need `api =
/// "0.6"` or later; the actions are checked (ids, titles, icons).
fn check_api_06(raw: &RawManifest) -> Result<(), ManifestError> {
    let error = |message: String| Err(ManifestError(message));
    let needs = |what: &str| {
        Err(ManifestError(format!(
            "{what} needs api = \"0.6\" or later"
        )))
    };
    let new = api_at_least(&raw.api, 0, 6);
    if raw.permissions.claude_remote && !new {
        return needs("the permission claude-remote");
    }
    if raw.permissions.tasks && !new {
        return needs("the permission tasks");
    }
    if raw.task_source && !new {
        return needs("task-source");
    }
    if !raw.claude_actions.is_empty() && !new {
        return needs("[[claude-actions]]");
    }
    if !raw.claude_actions.is_empty()
        && !(raw.permissions.claude_remote || raw.permissions.agent_remote)
    {
        return error(
            "[[claude-actions]]: the choice comes to the plugin through claude-remote — add \
             claude-remote = true to [permissions]"
                .into(),
        );
    }
    check_actions("claude action", &raw.claude_actions)?;
    Ok(())
}

/// The keys of API 0.7: `agent` / `agent-remote` permissions, `[[agent-actions]]`, and `type =
/// "agent"` in `[[settings.fields]]` need `api = "0.7"` or later.
fn check_api_07(raw: &RawManifest) -> Result<(), ManifestError> {
    let error = |message: String| Err(ManifestError(message));
    let needs = |what: &str| {
        Err(ManifestError(format!(
            "{what} needs api = \"0.7\" or later"
        )))
    };
    let new = api_at_least(&raw.api, 0, 7);
    if raw.permissions.agent && !new {
        return needs("the permission agent");
    }
    if raw.permissions.agent_remote && !new {
        return needs("the permission agent-remote");
    }
    if !raw.agent_actions.is_empty() && !new {
        return needs("[[agent-actions]]");
    }
    if !raw.agent_actions.is_empty()
        && !(raw.permissions.agent_remote || raw.permissions.claude_remote)
    {
        return error(
            "[[agent-actions]]: the choice comes to the plugin through agent-remote — add \
             agent-remote = true to [permissions]"
                .into(),
        );
    }
    for setting in &raw.settings {
        for field in &setting.fields {
            if field.kind == "agent" && !new {
                return needs("field type \"agent\"");
            }
        }
    }
    check_actions("agent action", &raw.agent_actions)?;
    if !raw.claude_actions.is_empty() && !raw.agent_actions.is_empty() {
        unique(
            "agent action",
            raw.claude_actions
                .iter()
                .chain(&raw.agent_actions)
                .map(|a| a.id.as_str()),
        )?;
    }
    Ok(())
}

/// The keys of API 0.8: `[[triggers]]`, `permissions.automations`, and `target-arg` /
/// `foreign-text` on `[[tools]]` need `api = "0.8"` or later.
fn check_api_08(raw: &RawManifest) -> Result<(), ManifestError> {
    let error = |message: String| Err(ManifestError(message));
    let needs = |what: &str| {
        Err(ManifestError(format!(
            "{what} needs api = \"0.8\" or later"
        )))
    };
    let new = api_at_least(&raw.api, 0, 8);
    if raw.permissions.automations && !new {
        return needs("the permission automations");
    }
    if !raw.triggers.is_empty() && !new {
        return needs("[[triggers]]");
    }
    for tool in &raw.tools {
        if tool.target_arg.is_some() && !new {
            return needs("tools.target-arg");
        }
        if tool.foreign_text.is_some() && !new {
            return needs("tools.foreign-text");
        }
        if let Some(arg) = &tool.target_arg
            && arg.trim().is_empty()
        {
            return error(format!("tool \"{}\": target-arg is empty", tool.name));
        }
    }
    unique("trigger", raw.triggers.iter().map(|t| t.id.as_str()))?;
    for trigger in &raw.triggers {
        let id_ok = !trigger.id.is_empty()
            && trigger.id.len() <= 40
            && trigger
                .id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_'));
        if !id_ok {
            return error(format!(
                "trigger \"{}\": lowercase letters, digits, - and _, up to 40",
                trigger.id
            ));
        }
        if trigger.title.trim().is_empty() {
            return error(format!("trigger \"{}\": the title is empty", trigger.id));
        }
        if let Some(icon) = &trigger.icon
            && icon.trim().is_empty()
        {
            return error(format!("trigger \"{}\": the icon is empty", trigger.id));
        }
        if let Some(schema) = &trigger.settings_schema {
            check_relative("triggers", schema)?;
        }
        if let Some(schema) = &trigger.payload_schema {
            check_relative("triggers", schema)?;
        }
    }
    Ok(())
}

/// The keys of API 0.9: `target-field` and `target-title` on `[[triggers]]` need `api = "0.9"` or
/// later.
fn check_api_09(raw: &RawManifest) -> Result<(), ManifestError> {
    let new = api_at_least(&raw.api, 0, 9);
    for trigger in &raw.triggers {
        for (key, value) in [
            ("target-field", &trigger.target_field),
            ("target-title", &trigger.target_title),
        ] {
            let Some(value) = value else {
                continue;
            };
            if !new {
                return Err(ManifestError(format!(
                    "triggers.{key} needs api = \"0.9\" or later"
                )));
            }
            if value.trim().is_empty() {
                return Err(ManifestError(format!(
                    "trigger \"{}\": {key} is empty",
                    trigger.id
                )));
            }
        }
    }
    Ok(())
}

fn check_actions(label: &str, actions: &[ClaudeActionSpec]) -> Result<(), ManifestError> {
    let error = |message: String| Err(ManifestError(message));
    unique(label, actions.iter().map(|a| a.id.as_str()))?;
    for action in actions {
        let id_ok = action
            .id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !id_ok {
            return error(format!(
                "{label} \"{}\": lowercase letters, digits and dashes",
                action.id
            ));
        }
        if action.title.trim().is_empty() {
            return error(format!("{label} \"{}\": the title is empty", action.id));
        }
        if let Some(icon) = &action.icon
            && icon.trim().is_empty()
        {
            return error(format!("{label} \"{}\": the icon is empty", action.id));
        }
    }
    Ok(())
}

/// The languages, grammars and language servers of a manifest.
type LanguageParts = (Vec<LanguageSpec>, Vec<GrammarSpec>, Vec<LanguageServerSpec>);

/// Whether `api` ("0.4") is `major.minor` or later. A version that isn't one (`"next"`) is not.
fn api_at_least(api: &str, major: u32, minor: u32) -> bool {
    let mut parts = api.trim().split('.').map(str::parse::<u32>);
    match (parts.next(), parts.next()) {
        (Some(Ok(have_major)), Some(Ok(have_minor))) => (have_major, have_minor) >= (major, minor),
        _ => false,
    }
}

/// A pattern of file names (`file-patterns`): not empty, no folders, every `[` closed. Flux
/// matches it with `flux_syntax::glob_matches`, which takes the same patterns.
fn check_file_pattern(language: &str, pattern: &str) -> Result<(), ManifestError> {
    let error = |why: &str| {
        Err(ManifestError(format!(
            "language \"{language}\": file pattern \"{pattern}\" — {why}"
        )))
    };
    if pattern.is_empty() {
        return error("it is empty");
    }
    if pattern.contains(['/', '\\']) {
        return error("a pattern of a file name, without folders");
    }
    let chars: Vec<char> = pattern.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '[' {
            i += 1;
            continue;
        }
        // A `]` right after `[` or `[!` is a member of the set, not its end.
        let mut end = i + 1;
        if matches!(chars.get(end), Some('!' | '^')) {
            end += 1;
        }
        if chars.get(end) == Some(&']') {
            end += 1;
        }
        match chars[end.min(chars.len())..].iter().position(|&c| c == ']') {
            Some(offset) => i = end + offset + 1,
            None => return error("a `[` without its `]`"),
        }
    }
    Ok(())
}

/// Checks the languages, grammars and servers of a manifest: ids, references between them, paths.
fn check_languages(
    api: &str,
    raw_languages: Vec<RawLanguage>,
    raw_grammars: Vec<RawGrammar>,
    raw_servers: Vec<RawLanguageServer>,
) -> Result<LanguageParts, ManifestError> {
    let error = |message: String| Err(ManifestError(message));
    unique("grammar", raw_grammars.iter().map(|g| g.id.as_str()))?;
    let mut grammars = Vec::new();
    for raw in raw_grammars {
        let source = match (raw.wasm, raw.builtin) {
            (Some(path), None) => {
                check_relative(&format!("grammar \"{}\"", raw.id), &path)?;
                let symbol = raw.symbol.unwrap_or_else(|| raw.id.replace('-', "_"));
                GrammarSourceSpec::Wasm { path, symbol }
            }
            (None, Some(name)) if raw.symbol.is_none() => GrammarSourceSpec::Builtin(name),
            _ => {
                return error(format!(
                    "grammar \"{}\": either `wasm` (with an optional `symbol`) or `builtin`",
                    raw.id
                ));
            }
        };
        grammars.push(GrammarSpec { id: raw.id, source });
    }
    unique("language", raw_languages.iter().map(|l| l.id.as_str()))?;
    let mut languages = Vec::new();
    for raw in raw_languages {
        if !is_valid_language_id(&raw.id) {
            return error(format!(
                "language \"{}\": lowercase letters, digits, \"-\", \"_\", \"+\", \"#\"",
                raw.id
            ));
        }
        if raw.name.trim().is_empty() {
            return error(format!("language \"{}\": the name is empty", raw.id));
        }
        if !grammars.iter().any(|grammar| grammar.id == raw.grammar) {
            return error(format!(
                "language \"{}\": the grammar \"{}\" isn't in [[grammars]]",
                raw.id, raw.grammar
            ));
        }
        let highlights = raw.highlights.into_vec();
        if highlights.is_empty() {
            return error(format!("language \"{}\": no highlights", raw.id));
        }
        for file in &highlights {
            check_relative(&format!("language \"{}\"", raw.id), file)?;
        }
        if let Some(icon) = &raw.icon {
            check_relative(&format!("language \"{}\"", raw.id), icon)?;
        }
        // The keys of API 0.4: to an older Flux they are unknown, so an older manifest can't have
        // them.
        for (key, used) in [
            ("injections", raw.injections.is_some()),
            ("file-patterns", raw.file_patterns.is_some()),
        ] {
            if used && !api_at_least(api, 0, 4) {
                return error(format!(
                    "language \"{}\": unknown field `{key}` (it needs api = \"0.4\")",
                    raw.id
                ));
            }
        }
        let injections = raw.injections.map(OneOrMany::into_vec).unwrap_or_default();
        for file in &injections {
            check_relative(&format!("language \"{}\"", raw.id), file)?;
        }
        let file_patterns = raw.file_patterns.unwrap_or_default();
        for pattern in &file_patterns {
            check_file_pattern(&raw.id, pattern)?;
        }
        if raw
            .extensions
            .iter()
            .any(|extension| extension.starts_with('.'))
        {
            return error(format!(
                "language \"{}\": extensions go without the dot (\"rs\", not \".rs\")",
                raw.id
            ));
        }
        languages.push(LanguageSpec {
            id: raw.id,
            name: raw.name,
            extensions: raw
                .extensions
                .into_iter()
                .map(|extension| extension.to_ascii_lowercase())
                .collect(),
            file_names: raw.file_names,
            file_patterns,
            aliases: raw.aliases,
            grammar: raw.grammar,
            highlights,
            injections,
            precedence: raw.precedence,
            lsp_id: raw.lsp_id,
            icon: raw.icon,
            icon_color: raw.icon_color,
        });
    }
    unique("language server", raw_servers.iter().map(|s| s.id.as_str()))?;
    let mut servers = Vec::new();
    for raw in raw_servers {
        if raw.command.trim().is_empty() {
            return error(format!("language server \"{}\": no command", raw.id));
        }
        if raw.languages.is_empty() && raw.extensions.is_empty() && raw.file_names.is_empty() {
            return error(format!(
                "language server \"{}\": which files — `languages`, `extensions` or `file-names`",
                raw.id
            ));
        }
        for (key, used) in [
            ("secondary", raw.secondary.is_some()),
            ("activation", raw.activation.is_some()),
        ] {
            if used && !api_at_least(api, 0, 4) {
                return error(format!(
                    "language server \"{}\": unknown field `{key}` (it needs api = \"0.4\")",
                    raw.id
                ));
            }
        }
        let activation = match raw.activation {
            Some(activation) => Some(check_activation(&raw.id, activation)?),
            None => None,
        };
        servers.push(LanguageServerSpec {
            id: raw.id,
            command: raw.command,
            args: raw.args,
            languages: raw.languages,
            extensions: raw
                .extensions
                .into_iter()
                .map(|extension| extension.to_ascii_lowercase())
                .collect(),
            file_names: raw.file_names,
            initialization_options: raw.initialization_options.map(toml_to_json),
            settings: raw.settings.map(toml_to_json),
            install: raw.install.map(RawInstall::check),
            secondary: raw.secondary.unwrap_or(false),
            activation,
        });
    }
    Ok((languages, grammars, servers))
}

/// A server's `activation`: something to look for, patterns of file names without folders or
/// braces (`{a,b}` isn't a pattern: the variants are listed), package names.
fn check_activation(server: &str, raw: RawActivation) -> Result<ActivationSpec, ManifestError> {
    let error = |why: String| {
        Err(ManifestError(format!(
            "language server \"{server}\": activation — {why}"
        )))
    };
    if raw.files.is_empty() && raw.dependencies.is_empty() {
        return error("`files` or `dependencies`".into());
    }
    for pattern in &raw.files {
        if pattern.contains(['{', '}']) {
            return error(format!(
                "\"{pattern}\": no braces, list the variants (\"a.js\", \"a.ts\") or use `*`"
            ));
        }
        if let Err(why) = flux_platform::glob::check_glob(pattern) {
            return error(why);
        }
    }
    for name in &raw.dependencies {
        let parts: Vec<&str> = name.split('/').collect();
        let fine = !name.trim().is_empty()
            && parts.len() <= 2
            && parts
                .iter()
                .all(|part| flux_platform::glob::check_glob(part).is_ok());
        if !fine {
            return error(format!(
                "\"{name}\" isn't a package name (\"eslint\", \"@tailwindcss/*\")"
            ));
        }
    }
    Ok(ActivationSpec {
        files: raw.files,
        dependencies: raw.dependencies,
    })
}

fn unique<'a>(what: &str, ids: impl Iterator<Item = &'a str>) -> Result<(), ManifestError> {
    let mut seen = HashSet::new();
    for id in ids {
        if id.is_empty() {
            return Err(ManifestError(format!("a {what} without an id")));
        }
        if !seen.insert(id) {
            return Err(ManifestError(format!("two of {what} \"{id}\"")));
        }
    }
    Ok(())
}

impl RawSetting {
    fn check(self) -> Result<SettingSpec, ManifestError> {
        let key = self.key;
        let wrong = |expected: &str| {
            Err(ManifestError(format!(
                "setting \"{key}\": the default must be {expected}"
            )))
        };
        let default = self.default.map(toml_to_json);
        let (kind, default) = match self.kind.as_str() {
            "bool" => match default {
                None => (SettingKind::Bool, Value::Bool(false)),
                Some(value @ Value::Bool(_)) => (SettingKind::Bool, value),
                Some(_) => return wrong("true or false"),
            },
            "string" => match default {
                None => (SettingKind::String, Value::String(String::new())),
                Some(value @ Value::String(_)) => (SettingKind::String, value),
                Some(_) => return wrong("a string"),
            },
            "integer" => {
                let kind = SettingKind::Integer {
                    min: self.min,
                    max: self.max,
                };
                match default {
                    None => (kind, Value::from(self.min.unwrap_or(0).max(0))),
                    Some(value) if value.is_i64() => (kind, value),
                    Some(_) => return wrong("an integer"),
                }
            }
            "choice" => {
                if self.options.is_empty() {
                    return Err(ManifestError(format!(
                        "setting \"{key}\": a choice needs options"
                    )));
                }
                let first = Value::String(self.options[0].value.clone());
                match default {
                    None => (SettingKind::Choice(self.options), first),
                    Some(Value::String(value))
                        if self.options.iter().any(|option| option.value == value) =>
                    {
                        (SettingKind::Choice(self.options), Value::String(value))
                    }
                    Some(_) => return wrong("one of the options' values"),
                }
            }
            "string-list" => match default {
                None => (SettingKind::StringList, Value::Array(Vec::new())),
                Some(Value::Array(items)) if items.iter().all(Value::is_string) => {
                    (SettingKind::StringList, Value::Array(items))
                }
                Some(_) => return wrong("a list of strings"),
            },
            "secret" => match default {
                None => (SettingKind::Secret, Value::Null),
                Some(_) => {
                    return Err(ManifestError(format!(
                        "setting \"{key}\": a secret has no default"
                    )));
                }
            },
            "button" => match self.command {
                Some(command) => (
                    SettingKind::Button {
                        command,
                        argument: self.argument,
                    },
                    Value::Null,
                ),
                None => {
                    return Err(ManifestError(format!(
                        "setting \"{key}\": a button needs a command"
                    )));
                }
            },
            "status" => match default {
                None => (SettingKind::Status, Value::String(String::new())),
                Some(value @ Value::String(_)) => (SettingKind::Status, value),
                Some(_) => return wrong("a string"),
            },
            "section" => (SettingKind::Section, Value::Null),
            "text" => match default {
                None => (SettingKind::Text, Value::String(String::new())),
                Some(value @ Value::String(_)) => (SettingKind::Text, value),
                Some(_) => return wrong("a string"),
            },
            "records" => {
                if self.fields.is_empty() {
                    return Err(ManifestError(format!(
                        "setting \"{key}\": records need fields"
                    )));
                }
                let mut fields = Vec::new();
                for field in self.fields {
                    let field = field.check(&key)?;
                    if fields
                        .iter()
                        .any(|known: &RecordField| known.key == field.key)
                    {
                        return Err(ManifestError(format!(
                            "setting \"{key}\": the field \"{}\" is there twice",
                            field.key
                        )));
                    }
                    fields.push(field);
                }
                let default = default.unwrap_or(Value::Array(Vec::new()));
                if !records_fit(&fields, &default) {
                    return wrong("a list of records of the fields");
                }
                (SettingKind::Records(fields), default)
            }
            other => {
                return Err(ManifestError(format!(
                    "setting \"{key}\": unknown type \"{other}\" (bool, string, integer, choice, \
                     string-list, text, records, secret, button, status, section)"
                )));
            }
        };
        Ok(SettingSpec {
            key,
            title: self.title,
            description: self.description,
            kind,
            default,
        })
    }
}

fn toml_to_json(value: toml::Value) -> Value {
    match value {
        toml::Value::String(s) => Value::String(s),
        toml::Value::Integer(i) => Value::from(i),
        toml::Value::Float(f) => Value::from(f),
        toml::Value::Boolean(b) => Value::Bool(b),
        toml::Value::Datetime(d) => Value::String(d.to_string()),
        toml::Value::Array(items) => Value::Array(items.into_iter().map(toml_to_json).collect()),
        toml::Value::Table(table) => Value::Object(
            table
                .into_iter()
                .map(|(key, value)| (key, toml_to_json(value)))
                .collect(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_resolve_in_the_home_folder_with_the_systems_separators() {
        use flux_platform::PathStyle;
        let folder = FolderPermission {
            path: "~/.config/gh".into(),
            access: FolderAccess::Read,
        };
        assert_eq!(
            folder.resolve_in(Path::new("/Users/me"), PathStyle::Unix),
            PathBuf::from("/Users/me/.config/gh")
        );
        let home = Path::new(r"C:\Users\me");
        assert_eq!(
            folder.resolve_in(home, PathStyle::Windows),
            home.join(r".config\gh")
        );
        let windows_style = FolderPermission {
            path: r"~\.config\gh".into(),
            access: FolderAccess::Read,
        };
        assert_eq!(
            windows_style.resolve_in(home, PathStyle::Windows),
            home.join(r".config\gh")
        );
    }

    const TODO: &str = r#"
id = "flux.todo"
name = "TODO"
version = "0.1.0"
api = "0.2"
authors = ["Egor Ageev"]
description = "TODO comments."
wasm = "todo.wasm"

[permissions]
project = "read"

[[commands]]
id = "refresh"
title = "Refresh"

[[tool-windows]]
id = "todo"
title = "TODO"
icon = "icons/todo.svg"

[[settings]]
key = "patterns"
title = "Patterns"
type = "string-list"
default = ["\\bTODO\\b", "\\bFIXME\\b"]

[[settings]]
key = "scope"
title = "Scope"
type = "choice"
options = [{ value = "project", title = "Project" }, { value = "file", title = "Current File" }]
"#;

    #[test]
    fn reads_a_manifest() {
        let manifest = Manifest::parse(TODO).unwrap();
        assert_eq!(manifest.id, "flux.todo");
        assert_eq!(manifest.permissions.project, ProjectAccess::Read);
        assert_eq!(manifest.notifications, NotificationDisplay::Balloon);
        assert_eq!(manifest.command("refresh").unwrap().title, "Refresh");
        assert_eq!(
            manifest.tool_window("todo").unwrap().icon.as_deref(),
            Some("icons/todo.svg")
        );
        assert_eq!(
            manifest.setting("patterns").unwrap().default,
            serde_json::json!(["\\bTODO\\b", "\\bFIXME\\b"])
        );
        assert_eq!(
            manifest.setting("scope").unwrap().default,
            serde_json::json!("project")
        );
    }

    #[test]
    fn rejects_mistakes() {
        let bad_id = TODO.replace("flux.todo", "Flux TODO");
        assert!(Manifest::parse(&bad_id).unwrap_err().0.contains("id"));
        let unknown = format!("{TODO}\nhomepage = \"x\"");
        assert_eq!(
            Manifest::parse(&unknown).unwrap_err().0,
            "unknown field `homepage`"
        );
        let twice = format!("{TODO}\n[[commands]]\nid = \"refresh\"\ntitle = \"Again\"");
        assert!(Manifest::parse(&twice).unwrap_err().0.contains("refresh"));
        let wrong_default = TODO.replace("type = \"string-list\"", "type = \"bool\"");
        assert!(
            Manifest::parse(&wrong_default)
                .unwrap_err()
                .0
                .contains("patterns")
        );
    }

    #[test]
    fn permissions() {
        let text = TODO.replace(
            "project = \"read\"",
            "project = \"read\"\nnetwork = [\"api.github.com\", \"*.Yandex.ru\", \"localhost\"]\n\
             processes = [\"git\"]\nserver = true\nfolders = [{ path = \"~/.config/gh\" }]",
        );
        let permissions = Manifest::parse(&text).unwrap().permissions;
        assert!(permissions.allows_host("api.github.com"));
        assert!(!permissions.allows_host("github.com"));
        assert!(permissions.allows_host("yandex.ru"));
        assert!(permissions.allows_host("api.tracker.YANDEX.ru"));
        assert!(!permissions.allows_host("notyandex.ru"));
        assert!(permissions.allows_host("127.0.0.1"));
        assert!(permissions.allows_host("[::1]"));
        assert!(!permissions.any_host());
        assert!(permissions.allows_program("git"));
        assert!(permissions.allows_program("/usr/bin/git"));
        assert!(!permissions.allows_program("gh"));
        assert!(permissions.server && !permissions.terminal);
        assert_eq!(
            permissions.folders[0].resolve(Path::new("/Users/me")),
            Path::new("/Users/me/.config/gh")
        );
        assert_eq!(permissions.folders[0].access, FolderAccess::Read);
        for wrong in [
            "network = [\"https://api.github.com\"]",
            "network = [\"api.github.com/v3\"]",
            "processes = [\"/bin/sh\"]",
            "folders = [{ path = \"relative\" }]",
        ] {
            let text = TODO.replace("project = \"read\"", wrong);
            assert!(Manifest::parse(&text).is_err(), "{wrong}");
        }
        assert!(
            Manifest::parse(TODO)
                .unwrap()
                .permissions
                .network
                .is_empty()
        );
    }

    #[test]
    fn menus() {
        let with = |menu: &str| Manifest::parse(&format!("{TODO}\n[[menus]]\n{menu}"));
        let manifest =
            with("command = \"refresh\"\nlocation = \"tree\"\nwhen = \"folder\"").unwrap();
        assert_eq!(manifest.menus[0].location, MenuLocation::Tree);
        assert_eq!(manifest.menus[0].when, Some(MenuWhen::Folder));
        assert!(with("command = \"nope\"\nlocation = \"editor\"").is_err());
        assert!(with("command = \"refresh\"\nlocation = \"editor\"\nwhen = \"folder\"").is_err());
        assert!(with("command = \"refresh\"\nlocation = \"tab\"\nwhen = \"selection\"").is_err());
    }

    const RUST: &str = r#"
id = "flux.rust"
name = "Rust"
version = "0.1.0"
api = "0.2"

[[languages]]
id = "rust"
name = "Rust"
extensions = ["RS"]
aliases = ["rs"]
grammar = "rust"
highlights = "languages/rust/highlights.scm"
icon = "icons/rust.svg"
icon-color = "orange"

[[languages]]
id = "typescriptreact"
name = "TSX"
extensions = ["tsx"]
grammar = "tsx"
highlights = ["queries/javascript.scm", "queries/typescript.scm"]
precedence = "first-pattern"
lsp-id = "typescriptreact"

[[grammars]]
id = "rust"
wasm = "grammars/rust.wasm"

[[grammars]]
id = "tsx"
builtin = "tsx"

[[language-servers]]
id = "rust-analyzer"
command = "rust-analyzer"
languages = ["rust"]
initialization-options = { cargo = { features = "all" } }
install = { rustup = "rust-analyzer", fallback = { github = "rust-lang/rust-analyzer", asset = "rust-analyzer-{arch}-apple-darwin.gz", bin = "rust-analyzer" } }

[[language-servers]]
id = "pyright"
command = "pyright-langserver"
args = ["--stdio"]
extensions = ["py"]
install = { npm = ["pyright"], bin = "pyright-langserver" }

[[language-servers]]
id = "gopls"
command = "gopls"
file-names = ["go.mod"]
install = { go = "golang.org/x/tools/gopls", bin = "gopls" }

[[themes]]
file = "themes/night.toml"

[[icon-themes]]
file = "icon-themes/flux.toml"
"#;

    #[test]
    fn reads_declarative_contributions() {
        let manifest = Manifest::parse(RUST).unwrap();
        assert!(manifest.wasm.is_none());
        assert!(manifest.has_contributions());
        let rust = manifest.language("rust").unwrap();
        assert_eq!(rust.extensions, ["rs"]);
        assert_eq!(rust.highlights, ["languages/rust/highlights.scm"]);
        assert_eq!(rust.precedence, QueryPrecedence::LastPattern);
        assert_eq!(rust.lsp_id(), "rust");
        assert_eq!(rust.icon_color.as_deref(), Some("orange"));
        let tsx = manifest.language("typescriptreact").unwrap();
        assert_eq!(tsx.highlights.len(), 2);
        assert_eq!(tsx.precedence, QueryPrecedence::FirstPattern);
        assert_eq!(
            manifest.grammar("rust").unwrap().source,
            GrammarSourceSpec::Wasm {
                path: "grammars/rust.wasm".into(),
                symbol: "rust".into()
            }
        );
        assert_eq!(
            manifest.grammar("tsx").unwrap().source,
            GrammarSourceSpec::Builtin("tsx".into())
        );
        let servers = &manifest.language_servers;
        assert_eq!(
            servers[0].initialization_options,
            Some(serde_json::json!({ "cargo": { "features": "all" } }))
        );
        assert_eq!(
            servers[0].install,
            Some(InstallSpec::Rustup {
                component: "rust-analyzer".into(),
                fallback: Box::new(InstallSpec::GitHub {
                    repo: "rust-lang/rust-analyzer".into(),
                    asset: "rust-analyzer-{arch}-apple-darwin.gz".into(),
                    bin: "rust-analyzer".into(),
                }),
            })
        );
        assert_eq!(
            servers[1].install,
            Some(InstallSpec::Npm {
                packages: vec!["pyright".into()],
                bin: "pyright-langserver".into()
            })
        );
        assert_eq!(
            servers[2].install,
            Some(InstallSpec::Go {
                package: "golang.org/x/tools/gopls".into(),
                bin: "gopls".into()
            })
        );
        assert_eq!(manifest.themes[0].file, "themes/night.toml");
        assert_eq!(manifest.icon_themes[0].file, "icon-themes/flux.toml");
        let files = manifest.named_files();
        for file in [
            "languages/rust/highlights.scm",
            "icons/rust.svg",
            "grammars/rust.wasm",
            "themes/night.toml",
            "icon-themes/flux.toml",
        ] {
            assert!(files.contains(&file), "{file}");
        }
        assert!(!Manifest::parse(TODO).unwrap().has_contributions());
    }

    /// API 0.4: a language's injections and patterns of file names.
    const VUE: &str = r#"
id = "test.vue"
name = "Vue"
version = "0.1.0"
api = "0.4"

[[languages]]
id = "vue"
name = "Vue"
extensions = ["vue"]
grammar = "vue"
highlights = "languages/vue/highlights.scm"
injections = "languages/vue/injections.scm"

[[languages]]
id = "dotenv"
name = ".env"
file-names = [".env"]
file-patterns = [".env.*", "*.env", "[Dd]ocker.env[!~]"]
grammar = "vue"
highlights = "languages/dotenv/highlights.scm"
injections = ["languages/a.scm", "languages/b.scm"]

[[grammars]]
id = "vue"
wasm = "grammars/vue.wasm"
"#;

    /// API 0.4: a helper server and when it starts.
    const ESLINT: &str = r#"
id = "test.eslint"
name = "ESLint"
version = "0.1.0"
api = "0.4"

[[language-servers]]
id = "eslint"
command = "vscode-eslint-language-server"
languages = ["javascript", "vue"]
secondary = true
activation = { files = ["eslint.config.*", ".eslintrc*"], dependencies = ["eslint", "@eslint/*"] }

[[language-servers]]
id = "plain"
command = "plain"
extensions = ["zz"]
"#;

    #[test]
    fn api_04_reads_secondary_servers_and_their_activation() {
        let manifest = Manifest::parse(ESLINT).unwrap();
        let eslint = &manifest.language_servers[0];
        assert!(eslint.secondary);
        assert_eq!(
            eslint.activation,
            Some(ActivationSpec {
                files: vec!["eslint.config.*".into(), ".eslintrc*".into()],
                dependencies: vec!["eslint".into(), "@eslint/*".into()],
            })
        );
        let plain = &manifest.language_servers[1];
        assert!(!plain.secondary);
        assert_eq!(plain.activation, None);
        // Older APIs don't know the keys.
        for key in ["secondary = true\n", "activation = { files = [\"a\"] }\n"] {
            let text = ESLINT
                .replace("api = \"0.4\"", "api = \"0.3\"")
                .replace("secondary = true\n", "")
                .replace(
                    "activation = { files = [\"eslint.config.*\", \".eslintrc*\"], dependencies = [\"eslint\", \"@eslint/*\"] }\n",
                    key,
                );
            let err = Manifest::parse(&text).unwrap_err().0;
            assert!(err.contains("needs api = \"0.4\""), "{key}: {err}");
        }
        for wrong in [
            "activation = {}",
            "activation = { files = [\"tailwind.config.{js,ts}\"] }",
            "activation = { files = [\"config/eslint.js\"] }",
            "activation = { dependencies = [\"a/b/c\"] }",
            "activation = { dependencies = [\"\"] }",
            "activation = { files = [\"a\"], other = [\"b\"] }",
        ] {
            let text = ESLINT.replace(
                "activation = { files = [\"eslint.config.*\", \".eslintrc*\"], dependencies = [\"eslint\", \"@eslint/*\"] }",
                wrong,
            );
            assert!(Manifest::parse(&text).is_err(), "{wrong}");
        }
    }

    #[test]
    fn api_04_reads_injections_and_file_patterns() {
        let manifest = Manifest::parse(VUE).unwrap();
        let vue = manifest.language("vue").unwrap();
        assert_eq!(vue.injections, ["languages/vue/injections.scm"]);
        assert!(vue.file_patterns.is_empty());
        let dotenv = manifest.language("dotenv").unwrap();
        assert_eq!(
            dotenv.file_patterns,
            [".env.*", "*.env", "[Dd]ocker.env[!~]"]
        );
        assert_eq!(dotenv.injections, ["languages/a.scm", "languages/b.scm"]);
        let files = manifest.named_files();
        assert!(files.contains(&"languages/vue/injections.scm"));
        assert!(files.contains(&"languages/b.scm"));
        // A later API has them too.
        assert!(Manifest::parse(&VUE.replace("api = \"0.4\"", "api = \"0.5\"")).is_ok());
    }

    #[test]
    fn api_04_keys_need_api_04() {
        for api in ["0.3", "0.2", "next"] {
            let older = VUE.replace("api = \"0.4\"", &format!("api = \"{api}\""));
            let err = Manifest::parse(&older).unwrap_err().0;
            assert!(err.contains("unknown field `injections`"), "{api}: {err}");
            assert!(err.contains("api = \"0.4\""), "{err}");
            let patterns_only =
                older.replace("injections = \"languages/vue/injections.scm\"\n", "");
            let patterns_only = patterns_only.replace(
                "injections = [\"languages/a.scm\", \"languages/b.scm\"]\n",
                "",
            );
            let err = Manifest::parse(&patterns_only).unwrap_err().0;
            assert!(
                err.contains("unknown field `file-patterns`"),
                "{api}: {err}"
            );
        }
    }

    #[test]
    fn api_04_checks_patterns_and_paths() {
        for (right, wrong, says) in [
            ("\".env.*\"", "\"config/.env.*\"", "without folders"),
            ("\".env.*\"", "\"\"", "empty"),
            ("\"*.env\"", "\"*.[env\"", "`[` without its `]`"),
            (
                "injections = \"languages/vue/injections.scm\"",
                "injections = \"../vue/injections.scm\"",
                "a path in the plugin's folder",
            ),
        ] {
            let err = Manifest::parse(&VUE.replacen(right, wrong, 1))
                .unwrap_err()
                .0;
            assert!(err.contains(says), "{wrong}: {err}");
        }
        assert!(Manifest::parse(&VUE.replace("\"*.env\"", "\"[]x]\"")).is_ok());
    }

    #[test]
    fn rejects_contribution_mistakes() {
        for (wrong, right) in [
            ("grammar = \"rust\"", "grammar = \"nope\""),
            (
                "id = \"rust\"\nname = \"Rust\"",
                "id = \"Rust\"\nname = \"Rust\"",
            ),
            ("extensions = [\"RS\"]", "extensions = [\".rs\"]"),
            ("highlights = \"languages", "highlights = \"../languages"),
            (
                "wasm = \"grammars/rust.wasm\"",
                "wasm = \"grammars/rust.wasm\"\nbuiltin = \"rust\"",
            ),
            (
                "file = \"themes/night.toml\"",
                "file = \"/themes/night.toml\"",
            ),
            ("extensions = [\"py\"]", "extensions = []"),
            ("install = { go", "install = { goo"),
        ] {
            let text = RUST.replacen(wrong, right, 1);
            assert_ne!(text, RUST, "{wrong}");
            assert!(Manifest::parse(&text).is_err(), "{right}");
        }
        assert!(is_valid_language_id("c++"));
        assert!(is_valid_language_id("c#"));
        assert!(!is_valid_language_id("C"));
        assert!(!is_valid_language_id("a b"));
    }

    #[test]
    fn ids() {
        assert!(is_valid_id("flux.todo"));
        assert!(is_valid_id("someone.hello-world2"));
        assert!(!is_valid_id("Flux.todo"));
        assert!(!is_valid_id("flux..todo"));
        assert!(!is_valid_id("flux todo"));
        assert!(!is_valid_id(""));
    }

    /// API 0.3: settings that aren't values, commands only buttons run, Claude.
    const ACCOUNT: &str = r#"
id = "flux.yandex"
name = "Yandex"
version = "0.1.0"
api = "0.3"

[permissions]
claude = true

[[commands]]
id = "sign-in"
title = "Sign In"
palette = false

[[commands]]
id = "refresh"
title = "Refresh"

[[settings]]
key = "account"
type = "section"
title = "Account"
description = "Who is signed in."

[[settings]]
key = "account-status"
type = "status"
title = "Account"
default = "Not signed in"

[[settings]]
key = "sign-in-button"
type = "button"
title = "Sign In…"
command = "sign-in"
argument = "browser"

[[settings]]
key = "token"
type = "secret"
title = "Token"

[[settings]]
key = "minutes"
type = "integer"
title = "Minutes"
default = 5
min = 0
max = 60
"#;

    #[test]
    fn reads_the_settings_of_api_0_3() {
        let manifest = Manifest::parse(ACCOUNT).unwrap();
        assert!(manifest.permissions.claude);
        assert!(!manifest.permissions.is_empty());
        assert!(!manifest.command("sign-in").unwrap().palette);
        assert!(manifest.command("refresh").unwrap().palette);
        let kinds: Vec<&SettingKind> = manifest.settings.iter().map(|s| &s.kind).collect();
        assert_eq!(
            kinds[..4],
            [
                &SettingKind::Section,
                &SettingKind::Status,
                &SettingKind::Button {
                    command: "sign-in".into(),
                    argument: Some("browser".into()),
                },
                &SettingKind::Secret,
            ]
        );
        assert_eq!(
            manifest.setting("account-status").unwrap().default,
            Value::String("Not signed in".into())
        );
        assert!(!SettingKind::Secret.has_value());
        assert!(manifest.setting("minutes").unwrap().kind.has_value());
    }

    #[test]
    fn rejects_mistakes_in_settings_of_api_0_3() {
        let no_command = ACCOUNT.replace("command = \"sign-in\"\n", "");
        assert!(
            Manifest::parse(&no_command)
                .unwrap_err()
                .0
                .contains("a button needs a command")
        );
        let unknown = ACCOUNT.replace("command = \"sign-in\"", "command = \"log-in\"");
        assert_eq!(
            Manifest::parse(&unknown).unwrap_err().0,
            "setting \"sign-in-button\": the button's command \"log-in\" isn't in [[commands]]"
        );
        let secret_default = ACCOUNT.replace(
            "key = \"token\"\ntype = \"secret\"",
            "key = \"token\"\ntype = \"secret\"\ndefault = \"x\"",
        );
        assert!(
            Manifest::parse(&secret_default)
                .unwrap_err()
                .0
                .contains("a secret has no default")
        );
        let unknown_type = ACCOUNT.replace("type = \"section\"", "type = \"heading\"");
        assert!(
            Manifest::parse(&unknown_type)
                .unwrap_err()
                .0
                .contains("secret, button, status, section")
        );
    }

    #[test]
    fn checks_a_value_the_way_settings_does() {
        let manifest = Manifest::parse(ACCOUNT).unwrap();
        let minutes = manifest.setting("minutes").unwrap();
        assert!(minutes.check_value(&Value::from(60)).is_ok());
        assert_eq!(
            minutes.check_value(&Value::from(61)).unwrap_err(),
            "it must be a whole number from 0 to 60"
        );
        assert!(minutes.check_value(&Value::from("5")).is_err());
        let todo = Manifest::parse(TODO).unwrap();
        let scope = todo.setting("scope").unwrap();
        assert!(scope.check_value(&Value::from("file")).is_ok());
        assert_eq!(
            scope.check_value(&Value::from("folder")).unwrap_err(),
            "it must be one of \"project\", \"file\""
        );
        let patterns = todo.setting("patterns").unwrap();
        assert!(patterns.check_value(&serde_json::json!(["a", "b"])).is_ok());
        assert!(patterns.check_value(&serde_json::json!(["a", 1])).is_err());
        let token = manifest.setting("token").unwrap();
        assert_eq!(
            token.check_value(&Value::from("x")).unwrap_err(),
            "it has no value"
        );
    }

    /// Text and records (API 0.3), in the array-of-tables form a plugin's own actions take.
    const ACTIONS: &str = r#"
id = "test.actions"
name = "Actions"
version = "0.1.0"
api = "0.3"

[[settings]]
key = "template"
type = "text"
title = "Template"
default = """
Line one
Line two"""

[[settings]]
key = "actions"
type = "records"
title = "Actions"

[[settings.fields]]
key = "name"
title = "Name"
type = "string"

[[settings.fields]]
key = "prompt"
title = "Prompt"
type = "text"

[[settings.fields]]
key = "mode"
title = "Mode"
type = "choice"
default = "default"
options = [{ value = "default", title = "Default" }, { value = "plan", title = "Plan" }]

[[settings.fields]]
key = "favorite"
title = "On the board"
type = "bool"

[[settings.default]]
name = "Take to Work"
prompt = """
Take {key} to work."""
favorite = true

[[settings.default]]
name = "Plan"
mode = "plan"

[[settings]]
key = "after"
type = "bool"
title = "After"
"#;

    #[test]
    fn reads_text_and_records() {
        let manifest = Manifest::parse(ACTIONS).unwrap();
        let template = manifest.setting("template").unwrap();
        assert_eq!(template.kind, SettingKind::Text);
        assert_eq!(template.default, Value::from("Line one\nLine two"));
        assert!(template.kind.has_value());
        let actions = manifest.setting("actions").unwrap();
        let SettingKind::Records(fields) = &actions.kind else {
            panic!("not records: {:?}", actions.kind);
        };
        let kinds: Vec<(&str, &RecordFieldKind, &Value)> = fields
            .iter()
            .map(|field| (field.key.as_str(), &field.kind, &field.default))
            .collect();
        assert_eq!(
            kinds[0],
            ("name", &RecordFieldKind::String, &Value::from(""))
        );
        assert_eq!(
            kinds[1],
            ("prompt", &RecordFieldKind::Text, &Value::from(""))
        );
        assert_eq!(kinds[2].0, "mode");
        assert_eq!(kinds[2].2, &Value::from("default"));
        assert_eq!(
            kinds[3],
            ("favorite", &RecordFieldKind::Bool, &Value::Bool(false))
        );
        assert_eq!(
            actions.default,
            serde_json::json!([
                {"name": "Take to Work", "prompt": "Take {key} to work.", "favorite": true},
                {"name": "Plan", "mode": "plan"},
            ])
        );
        assert!(actions.kind.has_value());
        // The table after the records' own tables is a setting of its own.
        assert_eq!(manifest.setting("after").unwrap().kind, SettingKind::Bool);
    }

    #[test]
    fn checks_text_and_records_values() {
        let manifest = Manifest::parse(ACTIONS).unwrap();
        let template = manifest.setting("template").unwrap();
        assert!(template.check_value(&Value::from("a\nb")).is_ok());
        assert_eq!(
            template.check_value(&Value::from(1)).unwrap_err(),
            "it must be a string"
        );
        let actions = manifest.setting("actions").unwrap();
        // Missing keys are fine: the field's default.
        assert!(
            actions
                .check_value(&serde_json::json!([{"name": "Review"}, {}]))
                .is_ok()
        );
        assert!(actions.check_value(&serde_json::json!([])).is_ok());
        let fields = "it must be a list of records with the fields \"name\", \"prompt\", \
                      \"mode\", \"favorite\"";
        for wrong in [
            serde_json::json!({"name": "x"}),
            serde_json::json!([{"title": "x"}]),
            serde_json::json!([{"favorite": "yes"}]),
            serde_json::json!([{"mode": "fast"}]),
            serde_json::json!(["x"]),
        ] {
            assert_eq!(actions.check_value(&wrong).unwrap_err(), fields, "{wrong}");
        }
    }

    #[test]
    fn rejects_mistakes_in_text_and_records() {
        let error = |text: &str| Manifest::parse(text).unwrap_err().0;
        let not_a_string =
            ACTIONS.replace("default = \"\"\"\nLine one\nLine two\"\"\"", "default = 1");
        assert_eq!(
            error(&not_a_string),
            "setting \"template\": the default must be a string"
        );
        let no_fields = r#"
id = "test.actions"
name = "Actions"
version = "0.1.0"
api = "0.3"

[[settings]]
key = "actions"
type = "records"
title = "Actions"
"#;
        assert_eq!(error(no_fields), "setting \"actions\": records need fields");
        let twice = ACTIONS.replacen("key = \"prompt\"", "key = \"name\"", 1);
        assert_eq!(
            error(&twice),
            "setting \"actions\": the field \"name\" is there twice"
        );
        let wrong_default = ACTIONS.replace("favorite = true", "favorite = \"yes\"");
        assert_eq!(
            error(&wrong_default),
            "setting \"actions\": the default must be a list of records of the fields"
        );
        let unknown_type = ACTIONS.replace(
            "type = \"bool\"\n\n[[settings.default]]",
            "type = \"number\"\n\n[[settings.default]]",
        );
        assert_eq!(
            error(&unknown_type),
            "setting \"actions\", field \"favorite\": unknown type \"number\" (string, text, \
             bool, choice, agent)"
        );
        let no_options = ACTIONS.replace(
            "options = [{ value = \"default\", title = \"Default\" }, { value = \"plan\", title = \
             \"Plan\" }]\n",
            "",
        );
        assert_eq!(
            error(&no_options),
            "setting \"actions\", field \"mode\": a choice needs options"
        );
        let field_default = ACTIONS.replace("default = \"default\"", "default = \"fast\"");
        assert_eq!(
            error(&field_default),
            "setting \"actions\", field \"mode\": the default doesn't fit the type"
        );
    }

    /// A plugin of API 0.5 with a dialog and a block of its Settings page (FluxGram's sign-in
    /// and accounts).
    const DIALOG_AND_SETTINGS: &str = r#"
id = "test.accounts"
name = "Accounts"
version = "0.1.0"
api = "0.5"
wasm = "plugin.wasm"

[[tool-windows]]
id = "accounts"
title = "Accounts"
location = "settings"

[[tool-windows]]
id = "sign-in"
title = "Add Account"
location = "dialog"
"#;

    #[test]
    fn api_05_reads_dialog_and_settings_windows() {
        let manifest = Manifest::parse(DIALOG_AND_SETTINGS).unwrap();
        assert_eq!(
            manifest.tool_window("accounts").unwrap().location,
            ToolWindowLocation::Settings
        );
        assert_eq!(
            manifest.tool_window("sign-in").unwrap().location,
            ToolWindowLocation::Dialog
        );
        // A window on the Settings page gives the plugin a page there, settings or none.
        assert!(manifest.settings.is_empty());
        assert!(manifest.has_settings_page());
        let without = DIALOG_AND_SETTINGS.replace("location = \"settings\"", "");
        assert!(!Manifest::parse(&without).unwrap().has_settings_page());
    }

    #[test]
    fn write_tools_give_a_plugin_a_settings_page() {
        let base = r#"
id = "test.tools"
name = "Tools"
version = "0.1.0"
api = "0.5"
wasm = "plugin.wasm"

[[tools]]
name = "read"
title = "Read"
description = "Reads."
"#;
        assert!(!Manifest::parse(base).unwrap().has_settings_page());
        let with_write = format!(
            "{base}\n[[tools]]\nname = \"send\"\ntitle = \"Send\"\ndescription = \"Sends.\"\nwrite = true\n"
        );
        assert!(Manifest::parse(&with_write).unwrap().has_settings_page());
    }

    #[test]
    fn dialog_and_settings_windows_need_api_05() {
        for (location, other) in [("dialog", "settings"), ("settings", "dialog")] {
            let text = DIALOG_AND_SETTINGS
                .replace("api = \"0.5\"", "api = \"0.4\"")
                .replace(&format!("location = \"{other}\"\n"), "");
            let err = Manifest::parse(&text).unwrap_err().0;
            assert!(
                err.contains(&format!("location = \"{location}\"")) && err.contains("0.5"),
                "{location}: {err}"
            );
        }
    }

    /// A plugin of API 0.6 for remote work: the permissions, an action at a session in the
    /// pult, tasks it gives.
    const REMOTE: &str = r#"
id = "test.bot"
name = "Bot"
version = "0.1.0"
api = "0.6"
wasm = "plugin.wasm"
service = true
task-source = true

[permissions]
claude-remote = true
tasks = true

[[claude-actions]]
id = "telegram"
title = "Continue in Telegram"
icon = "send"
"#;

    #[test]
    fn api_06_reads_remote_work_and_tasks() {
        let manifest = Manifest::parse(REMOTE).unwrap();
        assert!(manifest.permissions.claude_remote && manifest.permissions.tasks);
        assert!(!manifest.permissions.is_empty());
        assert!(manifest.task_source);
        assert_eq!(
            manifest.claude_actions,
            vec![ClaudeActionSpec {
                id: "telegram".into(),
                title: "Continue in Telegram".into(),
                icon: Some("send".into()),
            }]
        );
        let plain = Manifest::parse(&REMOTE.replace("task-source = true\n", "")).unwrap();
        assert!(!plain.task_source);
    }

    #[test]
    fn remote_work_and_tasks_need_api_06() {
        let old = REMOTE.replace("api = \"0.6\"", "api = \"0.5\"");
        let err = Manifest::parse(&old).unwrap_err().0;
        assert!(err.contains("0.6"), "{err}");
        for (key, cut) in [
            ("claude-remote", "claude-remote = true\n"),
            ("tasks", "tasks = true\n"),
            ("task-source", "task-source = true\n"),
        ] {
            // Each key alone needs 0.6.
            let mut text = old.clone();
            for (_, other) in [
                ("claude-remote", "claude-remote = true\n"),
                ("tasks", "tasks = true\n"),
                ("task-source", "task-source = true\n"),
            ] {
                if other != cut {
                    text = text.replace(other, "");
                }
            }
            let text = text.replace(
                "\n[[claude-actions]]\nid = \"telegram\"\ntitle = \"Continue in Telegram\"\nicon = \
                 \"send\"\n",
                "",
            );
            let err = Manifest::parse(&text).unwrap_err().0;
            assert!(err.contains(key) && err.contains("0.6"), "{key}: {err}");
        }
    }

    #[test]
    fn claude_actions_are_checked() {
        let error = |text: &str| Manifest::parse(text).unwrap_err().0;
        let twice = format!("{REMOTE}\n[[claude-actions]]\nid = \"telegram\"\ntitle = \"Again\"\n");
        assert_eq!(error(&twice), "two of claude action \"telegram\"");
        let bad_id = REMOTE.replace("id = \"telegram\"", "id = \"Telegram!\"");
        assert_eq!(
            error(&bad_id),
            "claude action \"Telegram!\": lowercase letters, digits and dashes"
        );
        let no_title = REMOTE.replace("title = \"Continue in Telegram\"", "title = \" \"");
        assert_eq!(
            error(&no_title),
            "claude action \"telegram\": the title is empty"
        );
        let no_permission = REMOTE.replace("claude-remote = true\n", "");
        assert!(error(&no_permission).contains("claude-remote = true"));
    }

    #[test]
    fn api_07_reads_agent_permissions_actions_and_record_field() {
        let text = r#"
id = "test.agents"
name = "Agents Plugin"
version = "0.2.0"
api = "0.7"
wasm = "plugin.wasm"

[permissions]
agent = true
agent-remote = true

[[agent-actions]]
id = "continue"
title = "Continue in Telegram"

[[settings]]
key = "actions"
type = "records"
title = "Actions"

[[settings.fields]]
key = "name"
title = "Name"
type = "string"

[[settings.fields]]
key = "agent"
title = "Agent"
type = "agent"
"#;
        let manifest = Manifest::parse(text).unwrap();
        assert!(manifest.permissions.claude && manifest.permissions.claude_remote);
        assert_eq!(manifest.claude_actions.len(), 1);
        assert_eq!(manifest.claude_actions[0].id, "continue");
        let SettingKind::Records(fields) = &manifest.settings[0].kind else {
            panic!("expected records");
        };
        assert_eq!(fields[1].kind, RecordFieldKind::Agent);
        assert_eq!(fields[1].default, Value::String(String::new()));

        let old = text.replace("api = \"0.7\"", "api = \"0.6\"");
        let err = Manifest::parse(&old).unwrap_err().0;
        assert!(err.contains("0.7"), "{err}");
    }

    #[test]
    fn api_09_reads_a_triggers_target_field_and_title() {
        let text = r#"
id = "test.chats"
name = "Chats"
version = "0.1.0"
api = "0.9"
wasm = "plugin.wasm"
service = true

[[triggers]]
id = "new-message"
title = "New message"
target-field = "chat"
target-title = "Chat"
"#;
        let manifest = Manifest::parse(text).unwrap();
        let trigger = manifest.trigger("new-message").unwrap();
        assert_eq!(trigger.target_field.as_deref(), Some("chat"));
        assert_eq!(trigger.target_title.as_deref(), Some("Chat"));

        let old = text.replace("api = \"0.9\"", "api = \"0.8\"");
        let err = Manifest::parse(&old).unwrap_err().0;
        assert_eq!(err, "triggers.target-field needs api = \"0.9\" or later");
        let empty = text.replace("target-field = \"chat\"", "target-field = \" \"");
        let err = Manifest::parse(&empty).unwrap_err().0;
        assert_eq!(err, "trigger \"new-message\": target-field is empty");
    }
}
