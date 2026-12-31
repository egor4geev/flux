//! The interface's settings: appearance, Markdown, status bar, editor, welcome, projects.

use gpui::App;

#[cfg(test)]
use crate::model::settings::parse;
use crate::model::settings::{
    AppearanceSettings, EditorSettings, MarkdownLayout, ProjectSettings, Settings, UiStyle,
    WelcomeSettings, save,
};

/// Settings → Appearance.
pub fn appearance(cx: &App) -> AppearanceSettings {
    cx.try_global::<Settings>()
        .map(|settings| settings.appearance.clone())
        .unwrap_or_default()
}

/// Changes the appearance settings and saves them. Applying them (the theme, the icons, the
/// language) is up to the caller.
pub fn update_appearance(cx: &mut App, change: impl FnOnce(&mut AppearanceSettings)) {
    let settings = cx.default_global::<Settings>();
    change(&mut settings.appearance);
    save(settings);
}

/// Puts the look back as a new profile has it ([`Settings::reset_look`]) and saves it. Returns the
/// settings before, to apply what changed.
pub fn reset_look(cx: &mut App) -> Settings {
    let settings = cx.default_global::<Settings>();
    let before = settings.clone();
    settings.reset_look();
    save(settings);
    before
}

/// The look of the window (part 10.4).
pub fn ui_style(cx: &App) -> UiStyle {
    cx.try_global::<Settings>()
        .map(|settings| settings.appearance.ui_style)
        .unwrap_or_default()
}

/// The interface scale (part 10.4), 1.0 — 100 %.
pub fn ui_scale(cx: &App) -> f32 {
    cx.try_global::<Settings>()
        .map_or(1., |settings| settings.appearance.ui_scale)
}

/// Animations are on in the settings (`crate::motion::enabled` also asks macOS).
pub fn animations(cx: &App) -> bool {
    cx.try_global::<Settings>()
        .is_none_or(|settings| settings.appearance.animations)
}

/// How a Markdown file opens (part 10.4).
pub fn markdown_layout(cx: &App) -> MarkdownLayout {
    cx.try_global::<Settings>()
        .map(|settings| settings.markdown_layout)
        .unwrap_or_default()
}

pub fn set_markdown_layout(layout: MarkdownLayout, cx: &mut App) {
    let settings = cx.default_global::<Settings>();
    if settings.markdown_layout != layout {
        settings.markdown_layout = layout;
        save(settings);
    }
}

/// Settings → System → Projects.
pub fn projects(cx: &App) -> ProjectSettings {
    cx.try_global::<Settings>()
        .map(|settings| settings.projects)
        .unwrap_or_default()
}

/// Changes the project settings and saves them.
pub fn update_projects(cx: &mut App, change: impl FnOnce(&mut ProjectSettings)) {
    let settings = cx.default_global::<Settings>();
    change(&mut settings.projects);
    save(settings);
}

/// Settings → Editor (part 10.5).
pub fn editor(cx: &App) -> EditorSettings {
    cx.try_global::<Settings>()
        .map(|settings| settings.editor.clone())
        .unwrap_or_default()
}

/// Changes the editor settings and saves them.
pub fn update_editor(cx: &mut App, change: impl FnOnce(&mut EditorSettings)) {
    let settings = cx.default_global::<Settings>();
    change(&mut settings.editor);
    save(settings);
}

/// The welcome guide's settings (part 10.7).
pub fn welcome(cx: &App) -> WelcomeSettings {
    cx.try_global::<Settings>()
        .map(|settings| settings.welcome.clone())
        .unwrap_or_default()
}

pub fn update_welcome(cx: &mut App, change: impl FnOnce(&mut WelcomeSettings)) {
    let settings = cx.default_global::<Settings>();
    change(&mut settings.welcome);
    save(settings);
}

/// Settings → Memory: Flux's memory in the status bar (release 0.9.0).
pub fn memory_in_status_bar(cx: &App) -> bool {
    cx.try_global::<Settings>()
        .is_some_and(|settings| settings.memory_in_status_bar)
}

pub fn set_memory_in_status_bar(on: bool, cx: &mut App) {
    let settings = cx.default_global::<Settings>();
    settings.memory_in_status_bar = on;
    save(settings);
}

/// Settings → Boards: one list of always allowed sites for every board (release 0.12.0).
pub fn shared_board_sites(cx: &App) -> bool {
    cx.try_global::<Settings>()
        .is_some_and(|settings| settings.shared_board_sites)
}

pub fn set_shared_board_sites(on: bool, cx: &mut App) {
    let settings = cx.default_global::<Settings>();
    settings.shared_board_sites = on;
    save(settings);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::settings::{
        Accent, AgentConfig, AgentsSettings, ClaudeSettings, Density, FirstPanel, LandscapeScene,
        LandscapeSettings, LandscapeTime, LanguageChoice, OpenProjectIn, PanelsSettings,
        SubagentWorktree, ToolLayout, TypingSpeed, UpdatePreference, UpdateSettings, to_json,
    };
    use crate::notification_center::Display;
    use serde_json::json;
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::PathBuf;

    fn example_agents() -> AgentsSettings {
        AgentsSettings {
            default: Some("gemini".to_string()),
            diff_tabs: false,
            flux_tools: false,
            flux_instructions: false,
            subagent_worktree: SubagentWorktree::Keep,
            share_selection: false,
            restore_sessions: false,
            shell_commands: false,
            system_notifications: false,
            typing: false,
            typing_speed: TypingSpeed::Double,
            overrides: BTreeMap::from([(
                "gemini".to_string(),
                AgentConfig {
                    enabled: true,
                    path: Some(PathBuf::from("/Users/me/.local/bin/agy")),
                    model: Some("gemini-4-neon".to_string()),
                    effort: Some("high".to_string()),
                    mode: Some("accept-edits".to_string()),
                    country_check: true,
                    blocked_countries: vec!["RU".to_string()],
                    proxy: flux_agent::ProxyConfig::Direct,
                    extra_args: vec!["--sandbox".to_string()],
                    custom: BTreeMap::from([("disable_telemetry".to_string(), json!(true))]),
                },
            )]),
        }
    }

    fn example_appearance() -> AppearanceSettings {
        AppearanceSettings {
            theme: Some("Flux Day".to_string()),
            sync_with_os: true,
            light_theme: Some("Solarized Light".to_string()),
            dark_theme: Some("Flux Night".to_string()),
            accent: Accent::Color(0x38_7b_d5),
            syntax: Some("Solarized".to_string()),
            icon_theme: Some("Flux Icons".to_string()),
            language: LanguageChoice::Russian,
            ui_style: UiStyle::Flat,
            ui_scale: 1.25,
            density: Density::Compact,
            icon_size: 20.,
            ui_font: Some("Avenir Next".to_string()),
            code_font: Some("Menlo".to_string()),
            code_size: Some(12.5),
            animations: false,
        }
    }

    fn example_panels() -> PanelsSettings {
        PanelsSettings {
            first: FirstPanel::Files,
            console: false,
            title_button: false,
            strips: false,
            status_bar: false,
            breadcrumbs: false,
            tools: ToolLayout {
                left_top: vec!["project".to_string()],
                right_bottom: vec!["plugin:flux.todo/todo".to_string()],
                hidden: vec!["agents".to_string()],
                ..ToolLayout::default()
            },
            status: BTreeMap::from([("branch".to_string(), true)]),
        }
    }

    #[test]
    fn settings_round_trip_through_the_file() {
        let off = Settings {
            profile: 12,
            auto_install_servers: false,
            update_method: UpdatePreference::Rebase,
            log_branches: false,
            group_changed_files: true,
            do_not_disturb: true,
            notification_displays: BTreeMap::from([
                ("git".to_string(), Display::StickyBalloon),
                ("plugin:claude".to_string(), Display::Hidden),
            ]),
            share_usage: true,
            share_usage_explicit: true,
            confirm_terminate: false,
            disabled_plugins: BTreeSet::from(["flux.todo".to_string()]),
            dev_plugins: vec![PathBuf::from("/Users/me/dev/hello")],
            plugin_values: BTreeMap::from([(
                "flux.todo".to_string(),
                serde_json::Map::from_iter([("patterns".to_string(), json!(["TODO"]))]),
            )]),
            confirm_plugin_tools: BTreeMap::from([(
                "flux.fluxgram".to_string(),
                BTreeMap::from([("send_message".to_string(), false)]),
            )]),
            claude: ClaudeSettings {
                enabled: false,
                path: Some(PathBuf::from("/opt/homebrew/bin/claude")),
                model: Some("opus".to_string()),
                effort: Some("high".to_string()),
                permission_mode: Some("acceptEdits".to_string()),
                diff_tabs: false,
                share_selection: false,
                show_limits: false,
                extra_args: vec!["--verbose".to_string()],
                restore_sessions: false,
                flux_tools: false,
                report_problems: false,
                answer_commands: false,
                system_notifications: false,
                country_check: false,
                blocked_countries: vec!["RU".to_string(), "BY".to_string()],
                proxy: flux_agent::ProxyConfig::Custom("http://127.0.0.1:7890".to_string()),
            },
            appearance: example_appearance(),
            landscape: LandscapeSettings {
                scene: LandscapeScene::Off,
                time: LandscapeTime::Evening,
                motion: false,
            },
            panels: example_panels(),
            check_plugin_updates: false,
            ignored_suggestions: BTreeSet::from(["*.rs".to_string()]),
            projects: ProjectSettings {
                open_in: OpenProjectIn::NewWindow,
                reopen: false,
            },
            markdown_layout: MarkdownLayout::Preview,
            editor: EditorSettings {
                soft_wrap_files: vec!["*.md".to_string(), "COMMIT_EDITMSG".to_string()],
                soft_wrap_indent: false,
                soft_wrap_extra_indent: 2,
                soft_wrap_signs_current_line_only: false,
                close_brackets_and_quotes: false,
                debug_values: false,
            },
            welcome: WelcomeSettings { whats_new: false },
            updates: UpdateSettings {
                check_automatically: false,
                channel: flux_update::Channel::Beta,
            },
            memory_in_status_bar: true,
            shared_board_sites: true,
            lsp: serde_json::Map::from_iter([(
                "rust-analyzer".to_string(),
                json!({ "settings": { "rust-analyzer": { "check": { "command": "clippy" } } } }),
            )]),
            agents: example_agents(),
            unknown: serde_json::Map::new(),
            error: None,
            path: None,
        };
        assert_eq!(parse(&to_json(&off)), off);
        assert_eq!(parse(&to_json(&Settings::default())), Settings::default());
    }

    #[test]
    fn a_profile_of_an_older_beta_gets_the_new_keys_at_their_defaults() {
        // As 0.10.0-beta.2.1 wrote it, with a key of a newer Flux among them.
        let beta = json!({
            "profile": 10,
            "appearance": {
                "theme": "Native Dark",
                "sync_with_os": false,
                "density": "compact",
                "code_font": "Menlo",
                "glow": 3,
            },
            "panels": {
                "first": "files",
                "console": false,
                "tools": { "left_top": ["project"], "hidden": ["agents"] },
                "status": { "branch": true },
            },
        });
        let settings = parse(&beta.to_string());
        assert_eq!(settings.appearance.accent, Accent::Theme);
        assert_eq!(settings.appearance.syntax, None);
        assert_eq!(settings.appearance.ui_font, None);
        assert!(settings.editor.close_brackets_and_quotes);
        assert!(settings.editor.debug_values);
        let panels = &settings.panels;
        assert!(panels.title_button && panels.strips && panels.status_bar && panels.breadcrumbs);
        // What the user had stays, the unknown key too.
        assert_eq!(settings.appearance.density, Density::Compact);
        assert_eq!(settings.appearance.code_font.as_deref(), Some("Menlo"));
        assert_eq!(panels.first, FirstPanel::Files);
        assert_eq!(panels.tools.left_top, ["project"]);
        assert!(panels.status_shown("branch"));
        let written: serde_json::Value = serde_json::from_str(&to_json(&settings)).unwrap();
        assert_eq!(written["appearance"]["glow"], 3);
        // A value of the wrong kind is the default, not the end of the file.
        let broken = json!({
            "profile": 10,
            "appearance": { "accent": "bright", "syntax": 4, "ui_font": " " },
            "panels": { "strips": "no", "breadcrumbs": false },
        });
        let settings = parse(&broken.to_string());
        assert_eq!(settings.appearance, AppearanceSettings::default());
        assert!(settings.panels.strips && !settings.panels.breadcrumbs);
    }
}
