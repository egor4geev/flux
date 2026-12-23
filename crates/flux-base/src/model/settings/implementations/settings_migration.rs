//! Bringing a profile of Flux 0.9.0 to this one: data in, data out, before the file is read into
//! [`Settings`](crate::model::settings::Settings).
//!
//! The file says whose it is with `profile` ([`PROFILE`]). 0.9.0 doesn't write the key, but keeps it
//! as any key it doesn't know: a profile brought here once stays marked through a return to 0.9.0 and
//! an update again, and what the user chose since isn't touched. A file without the mark is a profile
//! of 0.9.0; a missing or an empty one is a new profile, which takes the defaults as they are.
//!
//! Nothing is written here: until the user changes a setting (or opens the file in a tab), the file
//! stays as 0.9.0 left it, and reading it again gives the same.

use serde_json::{Map, Value};

use crate::model::settings::FirstPanel;

/// The profile this Flux writes (`profile`), after the release that changed it.
pub(in crate::model::settings) const PROFILE: u64 = 10;

/// The names are the profile's, not the theme list's: a later rename there leaves the step from
/// 0.9.0 as it was.
const NATIVE_DARK: &str = "Native Dark";

const NATIVE_LIGHT: &str = "Native Light";

/// The profile of the file `raw`. A mark Flux can't read is still a mark: 0.9.0 has none.
pub(in crate::model::settings) fn profile(raw: &Value) -> u64 {
    match raw.get("profile") {
        Some(mark) => mark.as_u64().unwrap_or(PROFILE),
        None => 0,
    }
}

/// Whether the file is an older Flux's: it has something in it and no mark of this one.
pub(in crate::model::settings) fn outdated(raw: &Value) -> bool {
    raw.as_object().is_some_and(|file| !file.is_empty()) && profile(raw) < PROFILE
}

/// The file `raw` as this Flux would have it: an older profile with what the user saw in it written
/// out, wherever the defaults are others now; a new or a marked one as it is.
pub(in crate::model::settings) fn migrate(raw: &Value) -> Value {
    let mut value = raw.clone();
    if !outdated(raw) {
        return value;
    }
    if let Some(file) = value.as_object_mut() {
        file.insert("profile".to_string(), Value::from(PROFILE));
        migrate_theme(section(file, "appearance"));
        // Shown by default now: whoever didn't turn it on had it off.
        let memory = section(file, "memory");
        if !is_bool(memory, "status_bar") {
            memory.insert("status_bar".to_string(), Value::from(false));
        }
        // The project's files stay in front, as they were.
        let panels = section(file, "panels");
        let first = panels.get("first").and_then(Value::as_str);
        if first.and_then(FirstPanel::from_key).is_none() {
            let files = Value::from(FirstPanel::Files.key());
            panels.insert("first".to_string(), files);
        }
    }
    value
}

/// Flux Night and Flux Day give way to Native, chosen or shown by default; a plugin's theme stays.
fn migrate_theme(appearance: &mut Map<String, Value>) {
    for key in ["theme", "light_theme", "dark_theme"] {
        let native = match appearance.get(key).and_then(Value::as_str) {
            Some("Flux Night") => NATIVE_DARK,
            Some("Flux Day") => NATIVE_LIGHT,
            _ => continue,
        };
        appearance.insert(key.to_string(), Value::from(native));
    }
    // A new profile follows the system; this one did only if it says so.
    if !is_bool(appearance, "sync_with_os") {
        appearance.insert("sync_with_os".to_string(), Value::from(false));
    }
    let follows = appearance.get("sync_with_os") == Some(&Value::Bool(true));
    let chosen = appearance.get("theme").and_then(Value::as_str);
    if !follows && chosen.is_none_or(|name| name.trim().is_empty()) {
        appearance.insert("theme".to_string(), Value::from(NATIVE_DARK));
    }
}

/// The object under `key`; anything else there is something Flux couldn't read, and gives way.
fn section<'a>(file: &'a mut Map<String, Value>, key: &str) -> &'a mut Map<String, Value> {
    let entry = file.entry(key).or_insert_with(|| Value::Object(Map::new()));
    if !entry.is_object() {
        *entry = Value::Object(Map::new());
    }
    entry.as_object_mut().expect("made an object above")
}

fn is_bool(object: &Map<String, Value>, key: &str) -> bool {
    object.get(key).is_some_and(Value::is_boolean)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::settings::{
        Density, LandscapeScene, LandscapeSettings, LanguageChoice, Settings, ToolLayout, ToolZone,
        UiStyle, UpdatePreference, parse_file, to_json,
    };
    use serde_json::json;

    /// As Flux 0.9.0 wrote them (its own code, tag `v0.9.0`).
    const DEFAULT: &str = include_str!("../../../../tests/fixtures/profiles/0.9.0-default.json");
    const FULL: &str = include_str!("../../../../tests/fixtures/profiles/0.9.0-full.json");
    const PLUGIN_THEME: &str =
        include_str!("../../../../tests/fixtures/profiles/0.9.0-plugin-theme.json");
    /// Edited by hand.
    const DAMAGED: &str = include_str!("../../../../tests/fixtures/profiles/0.9.0-damaged.json");
    const UNKNOWN: &str =
        include_str!("../../../../tests/fixtures/profiles/0.9.0-unknown-keys.json");
    /// Written by 0.10.0, and the same file saved again by the code of 0.9.0.
    const MIGRATED: &str = include_str!("../../../../tests/fixtures/profiles/0.10.0.json");
    const BACK: &str =
        include_str!("../../../../tests/fixtures/profiles/0.10.0-saved-by-0.9.0.json");

    fn read(text: &str) -> Settings {
        parse_file(text).unwrap()
    }

    fn value(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    /// The appearance of a file with these keys: its three themes and whether it follows the system.
    fn themes(appearance: Value) -> [Option<String>; 4] {
        let read = read(&json!({ "appearance": appearance }).to_string()).appearance;
        let sync = read.sync_with_os.then(|| "sync".to_string());
        [read.theme, read.light_theme, read.dark_theme, sync]
    }

    #[test]
    fn a_new_profile_has_the_new_defaults() {
        for text in ["", " \n", "{}", r#"{"profile": 10}"#] {
            assert_eq!(read(text), Settings::default(), "{text}");
        }
        let new = Settings::default();
        assert!(new.appearance.sync_with_os);
        assert_eq!(new.appearance.theme, None);
        assert_eq!(new.panels.first, FirstPanel::Agents);
        assert!(new.memory_in_status_bar);
        assert_eq!(value(&to_json(&new))["profile"], json!(10));
    }

    #[test]
    fn a_profile_of_0_9_0_looks_as_it_did() {
        let old = read(DEFAULT);
        assert_eq!(old.appearance.theme.as_deref(), Some("Native Dark"));
        assert!(!old.appearance.sync_with_os);
        assert_eq!(old.panels.first, FirstPanel::Files);
        assert!(!old.memory_in_status_bar);
        assert!(old.claude.show_limits);
        assert!(old.welcome.whats_new);
        assert_eq!(old.unknown, Map::new());
        // Nothing but these is changed: every key the file had is written back as it was.
        let mut expected = value(DEFAULT);
        expected["appearance"]["theme"] = json!("Native Dark");
        let written = value(&to_json(&old));
        assert_kept(&expected, &written, "");
    }

    #[test]
    fn every_choice_of_0_9_0_stays() {
        let old = read(FULL);
        assert_eq!(old.appearance.theme.as_deref(), Some("Native Light"));
        assert_eq!(old.appearance.light_theme.as_deref(), Some("Native Light"));
        assert_eq!(old.appearance.dark_theme.as_deref(), Some("Native Dark"));
        assert!(old.appearance.sync_with_os);
        assert_eq!(old.appearance.language, LanguageChoice::Russian);
        assert_eq!(old.appearance.ui_style, UiStyle::Flat);
        assert_eq!(old.panels.first, FirstPanel::Files);
        let mut expected = value(FULL);
        expected["appearance"]["theme"] = json!("Native Light");
        expected["appearance"]["light_theme"] = json!("Native Light");
        expected["appearance"]["dark_theme"] = json!("Native Dark");
        assert_kept(&expected, &value(&to_json(&old)), "");
    }

    /// Everything `expected` has is in `written`, the same; `written` may have more.
    fn assert_kept(expected: &Value, written: &Value, path: &str) {
        match (expected, written) {
            (Value::Object(expected), Value::Object(written)) => {
                for (key, value) in expected {
                    let path = format!("{path}/{key}");
                    let kept = written.get(key).unwrap_or_else(|| panic!("{path} is gone"));
                    assert_kept(value, kept, &path);
                }
            }
            _ => assert_eq!(expected, written, "{path}"),
        }
    }

    #[test]
    fn the_themes_of_flux_give_way_and_others_stay() {
        let text = |name: &str| Some(name.to_string());
        let (dark, light, sync) = (text("Native Dark"), text("Native Light"), text("sync"));
        assert_eq!(themes(json!({})), [dark.clone(), None, None, None]);
        assert_eq!(
            themes(json!({ "theme": "Flux Day" })),
            [light.clone(), None, None, None]
        );
        // Following the system without themes of its own, it goes on with the defaults.
        assert_eq!(
            themes(json!({ "sync_with_os": true })),
            [None, None, None, sync.clone()]
        );
        assert_eq!(
            themes(
                json!({ "sync_with_os": true, "light_theme": "Flux Day", "dark_theme": "Classic Dark" })
            ),
            [None, light, text("Classic Dark"), sync]
        );
        let plugin = read(PLUGIN_THEME).appearance;
        assert_eq!(plugin.theme.as_deref(), Some("Solarized Dark"));
        assert_eq!(plugin.light_theme.as_deref(), Some("Solarized Light"));
        assert_eq!(plugin.dark_theme.as_deref(), Some("Classic Dark"));
        assert_eq!(plugin.icon_theme.as_deref(), Some("Flux Icons"));
        assert!(!plugin.sync_with_os);
    }

    #[test]
    fn it_happens_once() {
        // Read again without a write, the file gives the same.
        for text in [DEFAULT, FULL, PLUGIN_THEME, DAMAGED, UNKNOWN] {
            let first = read(text);
            assert_eq!(read(text), first);
            // Written, it is marked and read as it is.
            let written = to_json(&first);
            assert!(!outdated(&value(&written)));
            assert_eq!(read(&written), first);
            assert_eq!(to_json(&read(&written)), written);
        }
        // Flux Night chosen since stays.
        let mut settings = read(DEFAULT);
        settings.appearance.theme = Some("Flux Night".to_string());
        settings.memory_in_status_bar = true;
        settings.panels.first = FirstPanel::Agents;
        assert_eq!(read(&to_json(&settings)), settings);
        // The mark itself broken is a mark; a newer Flux's stays.
        let marked = |mark: Value| {
            read(&json!({ "profile": mark, "appearance": { "theme": "Flux Night" } }).to_string())
        };
        for (mark, written) in [(json!("ten"), 10), (json!(null), 10), (json!(12), 12)] {
            let settings = marked(mark);
            assert_eq!(settings.appearance.theme.as_deref(), Some("Flux Night"));
            assert!(!settings.appearance.sync_with_os);
            assert_eq!(value(&to_json(&settings))["profile"], json!(written));
        }
    }

    #[test]
    fn a_return_to_0_9_0_loses_nothing() {
        let settings = read(MIGRATED);
        assert_eq!(settings.appearance.theme.as_deref(), Some("Flux Night"));
        assert_eq!(settings.appearance.density, Density::Compact);
        assert_eq!(settings.landscape.scene, LandscapeScene::Fuji);
        assert_eq!(
            settings.panels.tools.zone(ToolZone::RightTop),
            ["plugin:flux.todo/todo"]
        );
        // The sample is what this Flux writes.
        assert_eq!(to_json(&settings), MIGRATED);
        assert_eq!(read(BACK), settings);
        assert_eq!(to_json(&read(BACK)), MIGRATED);
    }

    #[test]
    fn a_broken_entry_takes_nothing_with_it() {
        let read = read(DAMAGED);
        let new = Settings::default();
        // What can't be read has its default (of 0.9.0, where that differs).
        assert_eq!(read.auto_install_servers, new.auto_install_servers);
        assert_eq!(read.update_method, UpdatePreference::default());
        assert_eq!(read.appearance.theme.as_deref(), Some("Native Dark"));
        assert!(!read.appearance.sync_with_os);
        assert_eq!(read.appearance.light_theme, None);
        assert_eq!(read.appearance.ui_scale, 1.);
        assert_eq!(read.appearance.density, Density::Spacious);
        assert_eq!(read.appearance.code_font, None);
        assert_eq!(read.appearance.code_size, None);
        assert_eq!(read.landscape, LandscapeSettings::default());
        assert_eq!(read.panels.first, FirstPanel::Files);
        assert!(read.panels.console);
        assert!(!read.memory_in_status_bar);
        assert_eq!(read.claude, new.claude);
        assert_eq!(read.projects, new.projects);
        assert_eq!(read.editor, new.editor);
        // Out of its limits, a size is the nearest within them.
        assert_eq!(read.appearance.icon_size, 22.);
        // The neighbours are as written.
        assert!(read.do_not_disturb);
        assert_eq!(read.notification_displays.len(), 1);
        assert_eq!(read.disabled_plugins.len(), 1);
        assert_eq!(read.dev_plugins.len(), 1);
        assert_eq!(read.plugin_values["flux.dotenv"]["mask"], json!(true));
        assert_eq!(read.confirm_plugin_tools["flux.fluxgram"].len(), 1);
        assert_eq!(read.appearance.language, LanguageChoice::Russian);
        assert!(!read.appearance.animations);
        assert!(!read.updates.check_automatically);
        assert_eq!(read.agents.overrides["gemini"].extra_args, ["--sandbox"]);
        assert!(!read.agents.overrides["gemini"].enabled);
        // A tool stands once, where it is named first.
        assert_eq!(
            read.panels.tools,
            ToolLayout {
                left_top: vec!["project".to_string(), "git".to_string()],
                right_bottom: vec!["plugin:flux.todo/todo".to_string()],
                ..ToolLayout::default()
            }
        );
        assert_eq!(read.panels.status.len(), 1);
        assert!(read.panels.status["branch"]);
    }

    /// A size that isn't a number can't come from a file, but may from the code.
    #[test]
    fn a_size_that_is_no_number_is_written_as_none() {
        let mut settings = Settings::default();
        settings.appearance.icon_size = f32::NAN;
        settings.appearance.code_size = Some(f32::INFINITY);
        settings.appearance.ui_scale = f32::NAN;
        assert_eq!(read(&to_json(&settings)), Settings::default());
    }

    #[test]
    fn unknown_keys_are_kept_at_any_depth() {
        let mut settings = read(UNKNOWN);
        settings.panels.tools.left_top.push("commit".to_string());
        let written = value(&to_json(&settings));
        assert_eq!(written["from_the_future"], json!({ "x": [1, 2] }));
        assert_eq!(written["git"]["signing"], json!({ "key": "main" }));
        assert_eq!(written["appearance"]["glow"], json!(0.5));
        assert_eq!(written["panels"]["splits"], json!(2));
        let tools = &written["panels"]["tools"];
        assert_eq!(tools["center"], json!(["agents"]));
        assert_eq!(tools["left_top"], json!(["project", "commit"]));
        let claude = &written["agents"]["claude"];
        assert_eq!(claude["later"], json!({ "depth": 4 }));
        // Read under its old name, written under the new one.
        assert_eq!(claude["mode"], json!("plan"));
        assert_eq!(claude.get("permission_mode"), None);
    }

    #[test]
    fn the_look_goes_back_to_the_defaults_alone() {
        let mut settings = read(MIGRATED);
        settings.appearance.language = LanguageChoice::Russian;
        let before = settings.clone();
        settings.reset_look();
        let mut expected = Settings::default().appearance;
        expected.language = LanguageChoice::Russian;
        assert_eq!(settings.appearance, expected);
        assert_eq!(settings.landscape, LandscapeSettings::default());
        assert!(settings.panels.tools.is_default());
        // The rest is as it was.
        settings.appearance = before.appearance.clone();
        settings.landscape = before.landscape;
        settings.panels.tools = before.panels.tools.clone();
        assert_eq!(settings, before);
    }
}
