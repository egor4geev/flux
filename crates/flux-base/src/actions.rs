//! Requests dispatched by the editor and menus, handled by the agent session.
pub use crate::api::{Ask, SettingsSection};
use crate::i18n::trf;
use gpui::{Action, actions};

/// Opens Settings on a specific section. Handled by the active window.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = settings, no_json)]
pub struct OpenSettingsSection(pub SettingsSection);

actions!(
    claude,
    [
        /// The selection (or the file) explained, in a new session.
        ExplainWithClaude,
        /// Connect an agent in Settings.
        OpenSettings,
        /// The problems in the selection (or on the caret's line) fixed, in a new session.
        FixWithClaude,
        /// The selection (or the file) reviewed for bugs, in a new session.
        FindProblemsWithClaude,
        /// Tests written for the selection (or the file), in a new session.
        WriteTestsWithClaude,
        /// Documentation written for the selection (or the declaration on the caret's line), in a
        /// new session.
        DocumentWithClaude,
    ]
);

/// The menu/button label of a ready request naming `agent_name` (outside the submenu: ⌥↵, hover,
/// command palette).
pub fn label_for(ask: Ask, agent_name: &str) -> String {
    match ask {
        Ask::Explain => trf("Explain with {0}", &[&agent_name]),
        Ask::Fix => trf("Fix with {0}", &[&agent_name]),
        Ask::FindProblems => trf("Find Problems with {0}", &[&agent_name]),
        Ask::WriteTests => trf("Write Tests with {0}", &[&agent_name]),
        Ask::Document => trf("Add Documentation with {0}", &[&agent_name]),
    }
}
