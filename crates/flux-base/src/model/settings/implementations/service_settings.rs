//! The services' settings: language servers, updates, notifications, terminating.

use std::collections::BTreeSet;

use gpui::App;
use serde_json::Value;

use crate::model::settings::{Settings, UpdatePreference, UpdateSettings, save};
use crate::notification_center::Display;

pub fn auto_install_servers(cx: &App) -> bool {
    cx.try_global::<Settings>()
        .is_none_or(|settings| settings.auto_install_servers)
}

pub fn set_auto_install_servers(on: bool, cx: &mut App) {
    let settings = cx.default_global::<Settings>();
    settings.auto_install_servers = on;
    save(settings);
}

pub fn update_method(cx: &App) -> UpdatePreference {
    cx.try_global::<Settings>()
        .map_or(UpdatePreference::default(), |settings| {
            settings.update_method
        })
}

pub fn set_update_method(method: UpdatePreference, cx: &mut App) {
    let settings = cx.default_global::<Settings>();
    settings.update_method = method;
    save(settings);
}

/// The log shows the tree of branches.
pub fn log_branches(cx: &App) -> bool {
    cx.try_global::<Settings>()
        .is_none_or(|settings| settings.log_branches)
}

pub fn set_log_branches(on: bool, cx: &mut App) {
    let settings = cx.default_global::<Settings>();
    settings.log_branches = on;
    save(settings);
}

/// The lists of changed files (a commit's, a comparison's, a stash's) are grouped by folder.
pub fn group_changed_files(cx: &App) -> bool {
    cx.try_global::<Settings>()
        .is_some_and(|settings| settings.group_changed_files)
}

pub fn set_group_changed_files(on: bool, cx: &mut App) {
    let settings = cx.default_global::<Settings>();
    settings.group_changed_files = on;
    save(settings);
}

pub fn do_not_disturb(cx: &App) -> bool {
    cx.try_global::<Settings>()
        .is_some_and(|settings| settings.do_not_disturb)
}

pub fn set_do_not_disturb(on: bool, cx: &mut App) {
    let settings = cx.default_global::<Settings>();
    settings.do_not_disturb = on;
    save(settings);
}

/// How the notifications of the group with `key` are shown, if the user chose it.
pub fn notification_display(key: &str, cx: &App) -> Option<Display> {
    cx.try_global::<Settings>()
        .and_then(|settings| settings.notification_displays.get(key).copied())
}

pub fn set_notification_display(key: &str, display: Display, cx: &mut App) {
    let settings = cx.default_global::<Settings>();
    settings
        .notification_displays
        .insert(key.to_string(), display);
    save(settings);
}

pub fn share_usage(cx: &App) -> bool {
    cx.try_global::<Settings>()
        .is_some_and(|settings| settings.share_usage)
}

pub fn set_share_usage(on: bool, cx: &mut App) {
    let settings = cx.default_global::<Settings>();
    settings.share_usage = on;
    settings.share_usage_explicit = true;
    save(settings);
}

pub fn confirm_terminate(cx: &App) -> bool {
    cx.try_global::<Settings>()
        .is_none_or(|settings| settings.confirm_terminate)
}

pub fn set_confirm_terminate(on: bool, cx: &mut App) {
    let settings = cx.default_global::<Settings>();
    settings.confirm_terminate = on;
    save(settings);
}

/// Settings → Updates (part 10.8).
pub fn updates(cx: &App) -> UpdateSettings {
    cx.try_global::<Settings>()
        .map(|settings| settings.updates.clone())
        .unwrap_or_default()
}

pub fn update_updates(cx: &mut App, change: impl FnOnce(&mut UpdateSettings)) {
    let settings = cx.default_global::<Settings>();
    change(&mut settings.updates);
    save(settings);
}

/// The user's settings of the language server `name` (part 10.5), as written under `lsp` in
/// `settings.json`; `None` — the language plugin's.
pub fn lsp_server(name: &str, cx: &App) -> Option<Value> {
    cx.try_global::<Settings>()
        .and_then(|settings| settings.lsp.get(name).cloned())
}

/// The user's settings of every language server (`lsp`), by server name.
pub fn lsp(cx: &App) -> serde_json::Map<String, Value> {
    cx.try_global::<Settings>()
        .map(|settings| settings.lsp.clone())
        .unwrap_or_default()
}

/// Changes the user's settings of language servers and saves them; the window's servers follow
/// (`lsp::settings`).
pub fn update_lsp(cx: &mut App, change: impl FnOnce(&mut serde_json::Map<String, Value>)) {
    let settings = cx.default_global::<Settings>();
    change(&mut settings.lsp);
    save(settings);
}

/// Whether the user ignored plugin suggestions for this kind of file ("*.rs", "Dockerfile").
pub fn suggestion_ignored(kind: &str, cx: &App) -> bool {
    cx.try_global::<Settings>()
        .is_some_and(|settings| settings.ignored_suggestions.contains(kind))
}

/// Ignores plugin suggestions for a kind of file ("Ignore extension").
pub fn ignore_suggestion(kind: &str, cx: &mut App) {
    let settings = cx.default_global::<Settings>();
    if settings.ignored_suggestions.insert(kind.to_string()) {
        save(settings);
    }
}

/// Replaces the kinds of files Flux doesn't suggest plugins for.
pub fn set_ignored_suggestions(kinds: BTreeSet<String>, cx: &mut App) {
    let settings = cx.default_global::<Settings>();
    settings.ignored_suggestions = kinds;
    save(settings);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::settings::{parse_file, to_json};
    use serde_json::json;

    #[test]
    fn keys_flux_doesnt_know_are_kept() {
        let text = r#"{
            "profile": 10,
            "from_the_future": { "x": [1, 2] },
            "appearance": { "theme": "Flux Day", "glow": 0.5 },
            "claude": { "later": true },
            "lsp": { "gopls": { "settings": { "gopls": { "staticcheck": true } } } },
            "notifications": { "groups": { "git": "log", "weird": "loud" } }
        }"#;
        let mut settings = parse_file(text).unwrap();
        assert_eq!(settings.appearance.theme.as_deref(), Some("Flux Day"));
        assert_eq!(
            settings.unknown,
            serde_json::Map::from_iter([
                ("from_the_future".to_string(), json!({ "x": [1, 2] })),
                ("appearance".to_string(), json!({ "glow": 0.5 })),
                ("claude".to_string(), json!({ "later": true })),
            ])
        );
        // Flux changes what it knows; the rest is written back as it was.
        settings.appearance.theme = Some("Flux Night".to_string());
        let written: Value = serde_json::from_str(&to_json(&settings)).unwrap();
        assert_eq!(written["from_the_future"], json!({ "x": [1, 2] }));
        assert_eq!(written["appearance"]["glow"], json!(0.5));
        assert_eq!(written["appearance"]["theme"], json!("Flux Night"));
        assert_eq!(written["claude"]["later"], json!(true));
        assert_eq!(written["claude"]["enabled"], json!(true));
        assert_eq!(
            written["lsp"],
            json!({ "gopls": { "settings": { "gopls": { "staticcheck": true } } } })
        );
        // A broken entry of a list Flux owns is not "unknown": it is dropped as before.
        assert_eq!(written["notifications"]["groups"], json!({ "git": "log" }));
        // And the round trip is stable.
        assert_eq!(parse_file(&to_json(&settings)).unwrap(), settings);
    }
}
