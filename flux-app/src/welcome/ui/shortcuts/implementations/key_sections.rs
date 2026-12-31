use gpui::{App, SharedString};

use crate::base::components as ui;
use crate::base::keymap::{self, KeyOs};
use crate::i18n::tr;
use crate::welcome::ui::shortcuts::KeySection;

/// What the window of keys lists. A command the keymap has no keys for isn't shown.
const SECTIONS: &[KeySection] = &[
    KeySection {
        title: "General",
        keys: &[
            ("settings::Toggle", "Settings"),
            ("file_finder::Toggle", "Find File"),
            ("project_search::Toggle", "Find in Files"),
            ("command_palette::Toggle", "Command Palette"),
            ("quick_switch::Toggle", "Quick Switch"),
            ("workspace::Open", "Open…"),
            ("workspace::NewFile", "New File"),
            ("workspace::CloseTab", "Close Tab"),
            ("workspace::Quit", "Quit Flux"),
        ],
    },
    KeySection {
        title: "Agents",
        keys: &[
            ("claude::NewSession", "New chat"),
            ("claude::ToggleClaude", "Show or Hide the Agents"),
            ("claude::AddSelectionToClaude", "Send Selection"),
            ("claude_composer::SendNow", "Send Now"),
            ("claude_composer::CycleMode", "Next Permission Mode"),
            ("claude_composer::Stop", "Stop the Agent"),
        ],
    },
    KeySection {
        title: "Windows",
        keys: &[
            ("file_tree::ToggleOpen", "Project"),
            ("git::ToggleCommitWindow", "Commit"),
            ("flows::Toggle", "Automations"),
            ("terminal::TogglePanel", "Terminal"),
            ("git::ToggleGitWindow", "Git"),
            ("diagnostics::ToggleProblems", "Problems"),
            ("run_panel::TogglePanel", "Run & Tests"),
            ("debug_panel::TogglePanel", "Debug"),
        ],
    },
    KeySection {
        title: "Editor",
        keys: &[
            ("find_bar::Deploy", "Find"),
            ("find_bar::DeployReplace", "Replace"),
            ("go_to_line::Toggle", "Go to Line"),
            ("navigation::GoToDefinition", "Go To Definition"),
            ("navigation::FindUsages", "Find Usages"),
            ("navigation::RenameSymbol", "Rename"),
            ("navigation::ReformatCode", "Reformat Code"),
            ("code_actions::ShowContextActions", "Context Actions"),
            ("editor::DeleteLine", "Delete Line"),
            ("editor::ToggleSoftWrap", "Soft-Wrap"),
        ],
    },
    KeySection {
        title: "Running and Debugging",
        keys: &[
            ("run::RunActive", "Run"),
            ("run::RunAtCaret", "Run at the Caret"),
            ("run::StopActive", "Stop"),
            ("debug::DebugActive", "Start Debugging"),
            ("debug::DebugAtCaret", "Debug at the Caret"),
            ("debug::ToggleBreakpoint", "Breakpoint"),
            ("debug::ShowBreakpoints", "All Breakpoints"),
            ("debug::Continue", "Continue"),
            ("debug::Pause", "Pause"),
            ("debug::StepOver", "Step Over"),
            ("debug::StepInto", "Step Into"),
            ("debug::StepOut", "Step Out"),
            ("debug::RunToCaret", "Run to the Caret"),
        ],
    },
    KeySection {
        title: "Version Control",
        keys: &[
            ("git::Branches", "Branches"),
            ("git::Commit", "Commit"),
            ("git::Push", "Push"),
            ("git::UpdateProject", "Update Project"),
            ("git::VcsOperations", "Git Menu"),
        ],
    },
];

/// The sections with what `query` finds: each command's name and its keys, as this system writes
/// them.
pub(in crate::welcome::ui::shortcuts) fn found(
    query: &str,
    cx: &App,
) -> Vec<(&'static str, Vec<(&'static str, SharedString)>)> {
    SECTIONS
        .iter()
        .filter_map(|section| {
            let rows: Vec<_> = section
                .keys
                .iter()
                .filter_map(|(action, label)| Some((tr(label), keys_of(action, cx)?)))
                .filter(|(label, keys)| matches(query, label, keys))
                .collect();
            (!rows.is_empty()).then(|| (tr(section.title), rows))
        })
        .collect()
}

fn keys_of(action: &str, cx: &App) -> Option<SharedString> {
    let action = cx.build_action(action, None).ok()?;
    let keys = ui::shortcut_for(action.as_ref(), cx)?;
    Some(keymap::label(KeyOs::current(), &keys).into_owned().into())
}

/// By a part of the name, or of the keys ("⌘F", "ctrl+f", "f12"), whatever the case.
fn matches(query: &str, label: &str, keys: &str) -> bool {
    let query = query.trim().to_lowercase();
    label.to_lowercase().contains(&query) || keys.to_lowercase().contains(&query)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_is_found_by_its_name_and_by_its_keys() {
        assert!(matches("", "Найти файл", "⌘P"));
        assert!(matches(" файл ", "Найти файл", "⌘P"));
        assert!(matches("⌘p", "Найти файл", "⌘P"));
        assert!(matches("ctrl+p", "Find File", "Ctrl+P"));
        assert!(!matches("ветки", "Найти файл", "⌘P"));
    }

    /// A renamed action would leave the window silently.
    #[test]
    fn every_command_exists() {
        let known: Vec<_> = gpui::generate_list_of_all_registered_actions()
            .map(|action| action.name)
            .collect();
        for (action, _) in SECTIONS.iter().flat_map(|section| section.keys) {
            assert!(known.contains(action), "{action}");
        }
    }
}
