//! User settings that persist between launches: `~/Library/Application Support/flux/settings.json`
//! (`FLUX_SETTINGS_FILE` — another file; in a scenario without it, nothing is read or written).
//! Edited in the Settings window (`settings_view`) and, since part 10.5, in the file
//! itself: Flux reads it again when it changes ([`reload`], the file watcher). Keys Flux
//! doesn't know are kept as written; a file of Flux 0.9.0 is read as the user had it there
//! (`settings_migration`); a file that isn't valid JSON is left alone — Flux keeps the
//! settings it has and doesn't write the file until it is fixed.

/// The enums, one per file.
mod enums {
    pub(super) mod accent;
    pub(super) mod density;
    pub(super) mod first_panel;
    pub(super) mod landscape_scene;
    pub(super) mod landscape_time;
    pub(super) mod language_choice;
    pub(super) mod markdown_layout;
    pub(super) mod open_project_in;
    pub(super) mod reload;
    pub(super) mod subagent_worktree;
    pub(super) mod tool_zone;
    pub(super) mod typing_speed;
    pub(super) mod ui_style;
    pub(super) mod update_preference;
}
/// The structs, one per file.
mod structs {
    pub(super) mod agent_config;
    pub(super) mod agents_settings;
    pub(super) mod appearance_settings;
    pub(super) mod claude_settings;
    pub(super) mod editor_settings;
    pub(super) mod file_error;
    pub(super) mod landscape_settings;
    pub(super) mod panels_settings;
    pub(super) mod project_settings;
    pub(super) mod settings;
    pub(super) mod status_item;
    pub(super) mod tool_layout;
    pub(super) mod tool_spec;
    pub(super) mod update_settings;
    pub(super) mod welcome_settings;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod accent;
    pub(super) mod agent_config;
    pub(super) mod agent_settings;
    pub(super) mod agents_settings;
    pub(super) mod appearance_settings;
    pub(super) mod claude_settings;
    pub(super) mod density;
    pub(super) mod editor_settings;
    pub(super) mod first_panel;
    pub(super) mod interface_settings;
    pub(super) mod landscape_scene;
    pub(super) mod landscape_settings;
    pub(super) mod landscape_time;
    pub(super) mod language_choice;
    pub(super) mod markdown_layout;
    pub(super) mod open_project_in;
    pub(super) mod panel_settings;
    pub(super) mod panels_settings;
    pub(super) mod plugin_settings;
    pub(super) mod project_settings;
    pub(super) mod service_settings;
    pub(super) mod settings;
    pub(super) mod settings_file_io;
    pub(super) mod settings_json;
    pub(super) mod settings_migration;
    pub(super) mod settings_parsing;
    pub(super) mod subagent_worktree;
    pub(super) mod tool_ids;
    pub(super) mod tool_layout;
    pub(super) mod tool_zone;
    mod typing_speed;
    pub(super) mod ui_style;
    pub(super) mod update_preference;
    pub(super) mod update_settings;
    pub(super) mod welcome_settings;
}

pub use enums::accent::Accent;
pub use enums::density::Density;
pub use enums::first_panel::FirstPanel;
pub use enums::landscape_scene::LandscapeScene;
pub use enums::landscape_time::LandscapeTime;
pub use enums::language_choice::LanguageChoice;
pub use enums::markdown_layout::MarkdownLayout;
pub use enums::open_project_in::OpenProjectIn;
pub use enums::reload::Reload;
pub use enums::subagent_worktree::SubagentWorktree;
pub use enums::tool_zone::ToolZone;
pub use enums::typing_speed::TypingSpeed;
pub use enums::ui_style::UiStyle;
pub use enums::update_preference::UpdatePreference;
pub use implementations::agent_settings::agent_config;
pub use implementations::agent_settings::agents;
pub use implementations::agent_settings::claude;
pub use implementations::agent_settings::update_agent_config;
pub use implementations::agent_settings::update_agents;
pub use implementations::interface_settings::animations;
pub use implementations::interface_settings::appearance;
pub use implementations::interface_settings::editor;
pub use implementations::interface_settings::markdown_layout;
pub use implementations::interface_settings::memory_in_status_bar;
pub use implementations::interface_settings::projects;
pub use implementations::interface_settings::reset_look;
pub use implementations::interface_settings::set_markdown_layout;
pub use implementations::interface_settings::set_memory_in_status_bar;
pub use implementations::interface_settings::set_shared_board_sites;
pub use implementations::interface_settings::shared_board_sites;
pub use implementations::interface_settings::ui_scale;
pub use implementations::interface_settings::ui_style;
pub use implementations::interface_settings::update_appearance;
pub use implementations::interface_settings::update_editor;
pub use implementations::interface_settings::update_projects;
pub use implementations::interface_settings::update_welcome;
pub use implementations::interface_settings::welcome;
pub use implementations::panel_settings::CODE_SIZES;
pub use implementations::panel_settings::ICON_SIZE;
pub use implementations::panel_settings::ICON_SIZES;
pub use implementations::panel_settings::density;
pub use implementations::panel_settings::icon_size;
pub use implementations::panel_settings::landscape;
pub use implementations::panel_settings::panels;
pub use implementations::panel_settings::set_status_shown;
pub use implementations::panel_settings::status_shown;
pub use implementations::panel_settings::update_landscape;
pub use implementations::panel_settings::update_panels;
pub use implementations::plugin_settings::add_dev_plugin;
pub use implementations::plugin_settings::check_plugin_updates;
pub use implementations::plugin_settings::confirm_plugin_tool;
pub use implementations::plugin_settings::dev_plugins;
pub use implementations::plugin_settings::plugin_enabled;
pub use implementations::plugin_settings::plugin_values;
pub use implementations::plugin_settings::remove_dev_plugin;
pub use implementations::plugin_settings::set_check_plugin_updates;
pub use implementations::plugin_settings::set_confirm_plugin_tool;
pub use implementations::plugin_settings::set_plugin_enabled;
pub use implementations::plugin_settings::set_plugin_value;
pub use implementations::service_settings::auto_install_servers;
pub use implementations::service_settings::confirm_terminate;
pub use implementations::service_settings::do_not_disturb;
pub use implementations::service_settings::ignore_suggestion;
pub use implementations::service_settings::lsp;
pub use implementations::service_settings::lsp_server;
pub use implementations::service_settings::notification_display;
pub use implementations::service_settings::set_auto_install_servers;
pub use implementations::service_settings::set_do_not_disturb;
pub use implementations::service_settings::set_ignored_suggestions;
pub use implementations::service_settings::set_notification_display;
pub use implementations::service_settings::set_update_method;
pub use implementations::service_settings::suggestion_ignored;
pub use implementations::service_settings::update_lsp;
pub use implementations::service_settings::update_method;
pub use implementations::service_settings::update_updates;
pub use implementations::service_settings::updates;
pub use implementations::service_settings::{
    group_changed_files, log_branches, set_group_changed_files, set_log_branches,
};
pub use implementations::service_settings::{set_confirm_terminate, set_share_usage, share_usage};
pub use implementations::settings_file_io::NOT_AN_OBJECT;
pub use implementations::settings_file_io::file_error;
pub use implementations::settings_file_io::file_outdated;
pub use implementations::settings_file_io::file_path;
pub use implementations::settings_file_io::first_run;
pub use implementations::settings_file_io::init;
pub use implementations::settings_file_io::reload;
pub use implementations::settings_file_io::save_file;
pub use implementations::settings_file_io::support_file;
pub use implementations::settings_parsing::parse_file;
pub use implementations::settings_parsing::proxy_url_valid;
pub use implementations::tool_ids::TOOLS;
pub use implementations::tool_ids::plugin_tool_id;
pub use implementations::tool_ids::status_items;
pub use structs::agent_config::AgentConfig;
pub use structs::agents_settings::AgentsSettings;
pub use structs::appearance_settings::AppearanceSettings;
pub use structs::claude_settings::ClaudeSettings;
pub use structs::editor_settings::EditorSettings;
pub use structs::file_error::FileError;
pub use structs::landscape_settings::LandscapeSettings;
pub use structs::panels_settings::PanelsSettings;
pub use structs::project_settings::ProjectSettings;
pub use structs::settings::Settings;
pub use structs::status_item::StatusItem;
pub use structs::tool_layout::ToolLayout;
pub use structs::tool_spec::ToolSpec;
pub use structs::update_settings::UpdateSettings;
pub use structs::welcome_settings::WelcomeSettings;

use implementations::agent_settings::sync_claude_into_agents;
use implementations::settings_file_io::save;
use implementations::settings_json::{known_json, to_json};
use implementations::settings_migration::{PROFILE, migrate, outdated, profile};
#[cfg(test)]
use implementations::settings_parsing::parse;
use implementations::settings_parsing::restore_unknown;
