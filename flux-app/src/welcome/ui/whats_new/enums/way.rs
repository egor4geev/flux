use crate::frame::settings_view::Section;

/// Where Try It of a card leads.
#[derive(Debug, Clone, PartialEq)]
pub enum Way {
    /// `action = "claude::ToggleClaude"`: an action by its name.
    Action(String),
    /// `settings = "agents#agents.typing"`: a page of Settings and, after `#`, a parameter on it.
    Settings(Section, Option<String>),
}
