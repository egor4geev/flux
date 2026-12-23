use gpui::{App, Hsla};

use crate::base::theme::UiColors;
use crate::i18n::{tr, trf};

/// The chip's namespace of the plugins' commands: one color for all of them.
pub(in crate::search::ui::command_palette) const PLUGIN_NAMESPACE: &str = "plugin";

/// The parts of the agents («claude composer», «claude turns») are one area for the reader.
pub(in crate::search::ui::command_palette) fn is_agents(namespace: &str) -> bool {
    namespace == "claude" || namespace.starts_with("claude ")
}

/// Chip color: each area of the app has its own shade.
pub(in crate::search::ui::command_palette) fn namespace_color(
    namespace: &str,
    ui: &UiColors,
) -> Hsla {
    match namespace {
        "editor" => ui.blue,
        "workspace" => ui.violet,
        "file tree" => ui.green,
        "find bar" => ui.amber,
        "project search" => ui.orange,
        "command palette" | "file finder" | "go to line" | "picker" => ui.teal,
        PLUGIN_NAMESPACE | "plugins" => ui.pink,
        "git" | "git window" | "git log" | "git sync" => ui.lime,
        namespace if is_agents(namespace) => ui.orange,
        "flows" => ui.indigo,
        _ => ui.indigo,
    }
}

/// Dynamic palette titles that follow the active default agent (part 3 — Multi-Agent UI).
pub(in crate::search::ui::command_palette) fn own_title_for(
    action: &str,
    cx: &App,
) -> Option<String> {
    let default_name = crate::base::agent_registry::default_agent_name(cx);
    match action {
        "claude::ToggleClaude" => Some(tr("Open Agents").to_string()),
        "flows::Toggle" => Some(tr("Automations").to_string()),
        "claude::OpenSettings" => Some(tr("Agents Settings…").to_string()),
        "claude::AddSelectionToClaude" => Some(match &default_name {
            Some(name) => trf("Send Selection to {0}", &[&name]),
            None => tr("Connect an agent…").to_string(),
        }),
        "claude::ExplainWithClaude" => Some(match &default_name {
            Some(name) => {
                crate::agents::actions::label_for(crate::agents::actions::Ask::Explain, name)
            }
            None => tr("Connect an agent…").to_string(),
        }),
        "claude::FixWithClaude" => Some(match &default_name {
            Some(name) => crate::agents::actions::label_for(crate::agents::actions::Ask::Fix, name),
            None => tr("Connect an agent…").to_string(),
        }),
        "claude::FindProblemsWithClaude" => Some(match &default_name {
            Some(name) => {
                crate::agents::actions::label_for(crate::agents::actions::Ask::FindProblems, name)
            }
            None => tr("Connect an agent…").to_string(),
        }),
        "claude::WriteTestsWithClaude" => Some(match &default_name {
            Some(name) => {
                crate::agents::actions::label_for(crate::agents::actions::Ask::WriteTests, name)
            }
            None => tr("Connect an agent…").to_string(),
        }),
        "claude::DocumentWithClaude" => Some(match &default_name {
            Some(name) => {
                crate::agents::actions::label_for(crate::agents::actions::Ask::Document, name)
            }
            None => tr("Connect an agent…").to_string(),
        }),
        _ => None,
    }
}

/// A command whose title isn't its action's name: as JetBrains IDEs call it, or as the menu bar
/// does (the Help menu, part 10.6).
pub(in crate::search::ui::command_palette) fn own_title(action: &str) -> Option<&'static str> {
    match action {
        "editor::ToggleSoftWrap" => Some("Soft-Wrap"),
        "help::ReportBug" => Some("Report a Bug…"),
        "help::SuggestFeature" => Some("Suggest a Feature…"),
        "help::AskQuestion" => Some("Ask a Question…"),
        "help::ShowLog" => Some("Show Log in Finder"),
        "help::ShowMemoryReport" => Some("Memory Report"),
        "help::OpenGuide" => Some("Welcome Guide"),
        "help::ShowShortcuts" => Some("Keyboard Shortcuts"),
        "help::ShowWhatsNew" => Some("What's New"),
        "updates::CheckForUpdates" => Some("Check for Updates…"),
        "workspace::ShowHome" => Some("Start Page"),
        "workspace::ToggleAppearance" => Some("Light or Dark Theme"),
        _ => None,
    }
}

/// "move word left" → "Move Word Left". The length in characters doesn't change, so match positions
/// stay valid (a letter that would expand when uppercased is left as is).
pub(in crate::search::ui::command_palette) fn title_case(text: &str) -> String {
    let mut title = String::with_capacity(text.len());
    let mut word_start = true;
    for c in text.chars() {
        let mut upper = c.to_uppercase();
        match (word_start, upper.next(), upper.next()) {
            (true, Some(single), None) => title.push(single),
            _ => title.push(c),
        }
        word_start = c == ' ';
    }
    title
}

/// `editor::MoveWordLeft` → "editor: move word left", `command_palette::Toggle` → "command palette:
/// toggle": the namespace, a colon, then the words from the CamelCase name.
pub fn humanize_action_name(name: &str) -> String {
    let (namespace, action) = name.rsplit_once("::").unwrap_or(("", name));
    let mut label = namespace.replace("::", " ").replace('_', " ");
    if !label.is_empty() {
        label.push_str(": ");
    }
    let chars: Vec<char> = action.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if c == '_' {
            label.push(' ');
            continue;
        }
        let prev = i.checked_sub(1).map(|p| chars[p]);
        let next = chars.get(i + 1).copied();
        // Word boundary: "moveWord", "move2Word", the end of an acronym as in "HTMLParser".
        let boundary = c.is_uppercase()
            && prev.is_some_and(|p| {
                p.is_lowercase()
                    || p.is_ascii_digit()
                    || (p.is_uppercase() && next.is_some_and(char::is_lowercase))
            });
        if boundary && !label.ends_with(' ') {
            label.push(' ');
        }
        label.extend(c.to_lowercase());
    }
    label
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_names_become_words() {
        assert_eq!(
            humanize_action_name("editor::MoveWordLeft"),
            "editor: move word left"
        );
        assert_eq!(
            humanize_action_name("workspace::NewFile"),
            "workspace: new file"
        );
        assert_eq!(
            humanize_action_name("command_palette::Toggle"),
            "command palette: toggle"
        );
        assert_eq!(humanize_action_name("editor::PageUp"), "editor: page up");
        assert_eq!(humanize_action_name("a::HTMLParser"), "a: html parser");
        assert_eq!(humanize_action_name("a::b::SaveAs"), "a b: save as");
        assert_eq!(humanize_action_name("Quit"), "quit");
        assert_eq!(humanize_action_name("x::Utf16Range"), "x: utf16 range");
    }

    #[test]
    fn titles_are_capitalized_word_by_word() {
        assert_eq!(title_case("move word left"), "Move Word Left");
        assert_eq!(title_case("file tree"), "File Tree");
        assert_eq!(title_case("utf16 range"), "Utf16 Range");
        assert_eq!(title_case(""), "");
        // ß uppercases to "SS", which would change the length, so the letter is left as is.
        assert_eq!(title_case("ßa b"), "ßa B");
    }
}
