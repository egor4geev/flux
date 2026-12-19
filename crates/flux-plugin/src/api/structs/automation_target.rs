//! A target (a chat, a task) a plugin offers to the pickers of the Automations window.

/// A target (a chat, a task) a plugin offers to the pickers of the Automations window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationTarget {
    /// What a flow stores: the form the plugin's tools take and its triggers' `target-field` holds.
    pub id: String,
    pub title: String,
    pub detail: Option<String>,
    /// Its events reach flows that bind no target.
    pub open: bool,
    /// Binding it makes the flow private (FluxGram's hidden chat, offered only while shown).
    pub private: bool,
}
