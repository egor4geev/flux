//! What each API version adds to the manifest, refused for a plugin built for an older one.

use std::ops::RangeInclusive;

use crate::api::ToolWindowLocation;
use crate::model::manifest::{
    ClaudeActionSpec, HELPER_PLATFORMS, ManifestError, RawManifest, check_install, check_relative,
    unique,
};

/// The sides a large window may have, in points (API 0.12): one that small still holds a header and
/// a field, one that large fits a big display.
const WINDOW_SIDES: RangeInclusive<u32> = 320..=1600;

/// Every version's keys, oldest first.
pub(in crate::model::manifest) fn check_api_versions(
    raw: &RawManifest,
) -> Result<(), ManifestError> {
    [
        check_api_05,
        check_api_06,
        check_api_07,
        check_api_08,
        check_api_09,
        check_api_12,
        check_api_13,
    ]
    .into_iter()
    .try_for_each(|check| check(raw))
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
            _ => None, // Older, or a newer one with a check of its own.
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
    // From 0.12 the permission to open chats is enough: the plugin gets the chosen chat alone.
    let opens_chats =
        api_at_least(&raw.api, 0, 12) && (raw.permissions.agent || raw.permissions.claude);
    if !raw.agent_actions.is_empty()
        && !(raw.permissions.agent_remote || raw.permissions.claude_remote || opens_chats)
    {
        return error(
            "[[agent-actions]]: the choice comes to the plugin through agent-remote (or, from API \
             0.12, agent) — add it to [permissions]"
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

/// The keys of API 0.12: `location = "window"` with its `width` and `height`, `always-ask` on
/// `[[tools]]` and `keep-secrets` need `api = "0.12"` or later.
fn check_api_12(raw: &RawManifest) -> Result<(), ManifestError> {
    let error = |message: String| Err(ManifestError(message));
    let needs = |what: &str| {
        Err(ManifestError(format!(
            "{what} needs api = \"0.12\" or later"
        )))
    };
    let new = api_at_least(&raw.api, 0, 12);
    for window in &raw.tool_windows {
        let large = window.location == ToolWindowLocation::Window;
        if large && !new {
            return needs("location = \"window\"");
        }
        for (key, value) in [("width", window.width), ("height", window.height)] {
            let Some(value) = value else {
                continue;
            };
            if !large {
                return error(format!(
                    "tool window \"{}\": {key} needs location = \"window\"",
                    window.id
                ));
            }
            if !WINDOW_SIDES.contains(&value) {
                return error(format!(
                    "tool window \"{}\": {key} is {} to {} points",
                    window.id,
                    WINDOW_SIDES.start(),
                    WINDOW_SIDES.end()
                ));
            }
        }
    }
    for tool in &raw.tools {
        if tool.always_ask && !new {
            return needs("tools.always-ask");
        }
        if tool.always_ask && !tool.write {
            return error(format!(
                "tool \"{}\": always-ask needs write = true",
                tool.name
            ));
        }
    }
    if raw.keep_secrets && !new {
        return needs("keep-secrets");
    }
    Ok(())
}

/// The keys of API 0.13: `[[debug-adapters]]`, and `install` of whole archives and Python packages
/// for a language server too.
fn check_api_13(raw: &RawManifest) -> Result<(), ManifestError> {
    let new = api_at_least(&raw.api, 0, 13);
    let needs = |what: &str| {
        Err(ManifestError(format!(
            "{what} needs api = \"0.13\" or later"
        )))
    };
    if !raw.debug_adapters.is_empty() && !new {
        return needs("[[debug-adapters]]");
    }
    for server in &raw.language_servers {
        let Some(install) = server.install.as_ref().filter(|install| install.is_whole()) else {
            continue;
        };
        if !new {
            return needs(&format!(
                "language server \"{}\": this `install`",
                server.id
            ));
        }
        check_install(&server.id, install)?;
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

/// Whether `api` ("0.4") is `major.minor` or later. A version that isn't one (`"next"`) is not.
pub(in crate::model::manifest) fn api_at_least(api: &str, major: u32, minor: u32) -> bool {
    let mut parts = api.trim().split('.').map(str::parse::<u32>);
    match (parts.next(), parts.next()) {
        (Some(Ok(have_major)), Some(Ok(have_minor))) => (have_major, have_minor) >= (major, minor),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{Manifest, RecordFieldKind, SettingKind};
    use serde_json::Value;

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
    fn agent_actions_need_only_agent_from_api_12() {
        let manifest = |api: &str, permission: &str| {
            Manifest::parse(&format!(
                r#"
id = "test.notes"
name = "Notes"
version = "0.1.0"
api = "{api}"
wasm = "plugin.wasm"

[permissions]
{permission} = true

[[agent-actions]]
id = "suggest"
title = "Suggest a Note"
"#
            ))
        };
        assert!(manifest("0.12", "agent").is_ok());
        assert!(manifest("0.12", "agent-remote").is_ok());
        assert!(manifest("0.12", "server").is_err());
        assert!(manifest("0.11", "agent").is_err());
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

    /// A plugin of API 0.12 with a large window and a tool that always asks (the notes).
    const NOTES: &str = r#"
id = "test.notes"
name = "Notes"
version = "0.1.0"
api = "0.12"
wasm = "plugin.wasm"

[[tool-windows]]
id = "notes"
title = "Notes"
location = "window"
width = 818
height = 540

[[tools]]
name = "save_note"
title = "Save a note"
description = "Saves a note."
write = true
always-ask = true
"#;

    #[test]
    fn api_12_reads_a_large_window_and_a_tool_that_always_asks() {
        let manifest = Manifest::parse(NOTES).unwrap();
        let window = manifest.tool_window("notes").unwrap();
        assert_eq!(window.location, ToolWindowLocation::Window);
        assert_eq!((window.width, window.height), (Some(818), Some(540)));
        assert!(manifest.tool("save_note").unwrap().always_ask);
        // Its question has no switch, so the plugin has no page in Settings.
        assert!(!manifest.has_settings_page());
        let may_be_off = NOTES.replace("always-ask = true\n", "");
        assert!(Manifest::parse(&may_be_off).unwrap().has_settings_page());
    }

    #[test]
    fn secrets_that_outlive_the_plugin_need_api_12() {
        let error = NOTES
            .replace("wasm = ", "keep-secrets = true\nwasm = ")
            .split("[[tool-windows]]")
            .next()
            .map(|text| {
                assert!(Manifest::parse(text).unwrap().keep_secrets);
                Manifest::parse(&text.replace("0.12", "0.11"))
                    .unwrap_err()
                    .0
            });
        assert_eq!(
            error.as_deref(),
            Some("keep-secrets needs api = \"0.12\" or later")
        );
        assert!(!Manifest::parse(NOTES).unwrap().keep_secrets);
    }

    #[test]
    fn large_windows_and_always_asking_tools_are_checked() {
        let error = |text: &str| Manifest::parse(text).unwrap_err().0;
        let old = NOTES.replace("api = \"0.12\"", "api = \"0.11\"");
        assert_eq!(
            error(&old),
            "location = \"window\" needs api = \"0.12\" or later"
        );
        let island = NOTES.replace("location = \"window\"\n", "");
        assert_eq!(
            error(&island),
            "tool window \"notes\": width needs location = \"window\""
        );
        let huge = NOTES.replace("width = 818", "width = 5000");
        assert_eq!(
            error(&huge),
            "tool window \"notes\": width is 320 to 1600 points"
        );
        let old_tool = old
            .replace("location = \"window\"\n", "")
            .replace("width = 818\nheight = 540\n", "");
        assert_eq!(
            error(&old_tool),
            "tools.always-ask needs api = \"0.12\" or later"
        );
        let reads = NOTES.replace("write = true\n", "");
        assert_eq!(
            error(&reads),
            "tool \"save_note\": always-ask needs write = true"
        );
    }
}
