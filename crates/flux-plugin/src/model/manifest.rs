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
//!
//! API 0.13 adds debug adapters, which need no code either: what they debug, how they are started
//! and what they are told.
//!
//! ```toml
//! [[debug-adapters]]
//! id = "php"
//! name = "PHP · Xdebug"
//! programs = ["php"]
//! extensions = ["php"]
//! command = "node"
//! args = ["{adapter-dir}", "--server={port}"]
//! arguments = { program = "{program}", args = "{args}", cwd = "{cwd}", env = "{env}" }
//! install = { github = "xdebug/vscode-php-debug", assets = { any = "php-debug-{version}.vsix" }, entry = "extension/out/phpDebug.js" }
//! ```

/// The enums, one per file.
mod enums {
    pub(super) mod one_or_many;
    pub(super) mod raw_install;
    pub(super) mod record_field_kind;
    pub(super) mod setting_kind;
    pub(super) mod trigger_source_spec;
}
/// The structs, one per file.
mod structs {
    pub(super) mod claude_action_spec;
    pub(super) mod claude_tool_spec;
    pub(super) mod command_spec;
    pub(super) mod folder_permission;
    pub(super) mod grammar_spec;
    pub(super) mod helper_file;
    pub(super) mod helper_spec;
    pub(super) mod icon_theme_spec;
    pub(super) mod language_spec;
    pub(super) mod manifest_error;
    pub(super) mod menu_spec;
    pub(super) mod permissions;
    pub(super) mod plugin_manifest;
    pub(super) mod raw_activation;
    pub(super) mod raw_debug_adapter;
    pub(super) mod raw_grammar;
    pub(super) mod raw_language;
    pub(super) mod raw_language_server;
    pub(super) mod raw_manifest;
    pub(super) mod raw_notifications;
    pub(super) mod raw_permissions;
    pub(super) mod raw_record_field;
    pub(super) mod raw_setting;
    pub(super) mod setting_spec;
    pub(super) mod status_item_spec;
    pub(super) mod theme_spec;
    pub(super) mod tool_window_spec;
    pub(super) mod trigger_spec;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod adapter_checks;
    pub(super) mod api_version_checks;
    pub(super) mod claude_tool_spec;
    pub(super) mod field_checks;
    pub(super) mod folder_permission;
    pub(super) mod helper_platforms;
    pub(super) mod ids;
    pub(super) mod language_checks;
    pub(super) mod language_spec;
    pub(super) mod manifest_error;
    pub(super) mod one_or_many;
    pub(super) mod permissions;
    pub(super) mod plugin_manifest;
    pub(super) mod raw_install;
    pub(super) mod raw_manifest;
    pub(super) mod raw_permissions;
    pub(super) mod raw_record_field;
    pub(super) mod raw_setting;
    pub(super) mod record_field_kind;
    pub(super) mod setting_kind;
    pub(super) mod setting_spec;
    pub(super) mod setting_values;
    pub(super) mod shown_by_default;
    pub(super) mod toml_values;
}

pub use enums::record_field_kind::RecordFieldKind;
pub use enums::setting_kind::SettingKind;
pub use enums::trigger_source_spec::TriggerSourceSpec;
pub use implementations::helper_platforms::HELPER_PLATFORMS;
pub use implementations::helper_platforms::helper_platform;
pub use implementations::ids::is_valid_id;
pub use implementations::ids::is_valid_language_id;
pub use structs::claude_action_spec::ClaudeActionSpec;
pub use structs::claude_tool_spec::ClaudeToolSpec;
pub use structs::command_spec::CommandSpec;
pub use structs::folder_permission::FolderPermission;
pub use structs::grammar_spec::GrammarSpec;
pub use structs::helper_file::HelperFile;
pub use structs::helper_spec::HelperSpec;
pub use structs::icon_theme_spec::IconThemeSpec;
pub use structs::language_spec::LanguageSpec;
pub use structs::manifest_error::ManifestError;
pub use structs::menu_spec::MenuSpec;
pub use structs::permissions::Permissions;
pub use structs::plugin_manifest::Manifest;
pub use structs::setting_spec::SettingSpec;
pub use structs::status_item_spec::StatusItemSpec;
pub use structs::theme_spec::ThemeSpec;
pub use structs::tool_window_spec::ToolWindowSpec;
pub use structs::trigger_spec::TriggerSpec;

use enums::one_or_many::OneOrMany;
use enums::raw_install::RawInstall;
use implementations::adapter_checks::{check_adapters, check_install};
use implementations::api_version_checks::{api_at_least, check_api_versions};
use implementations::field_checks::{check_relative, unique};
use implementations::language_checks::check_languages;
use implementations::setting_values::records_fit;
use implementations::shown_by_default::shown;
use implementations::toml_values::toml_to_json;
use structs::raw_activation::RawActivation;
use structs::raw_debug_adapter::RawDebugAdapter;
use structs::raw_grammar::RawGrammar;
use structs::raw_language::RawLanguage;
use structs::raw_language_server::RawLanguageServer;
use structs::raw_manifest::RawManifest;
use structs::raw_notifications::RawNotifications;
use structs::raw_permissions::RawPermissions;
use structs::raw_record_field::RawRecordField;
use structs::raw_setting::RawSetting;

pub use crate::api::{
    ActivationSpec, ChoiceOption, DebugAdapterSpec, FolderAccess, GrammarSourceSpec, InstallSpec,
    LanguageServerSpec, MenuLocation, MenuWhen, NotificationDisplay, ProjectAccess,
    QueryPrecedence, RecordField, ToolWindowLocation,
};
