use crate::base::icons::IconName;
use crate::welcome::ui::whats_new::Text;

/// A thing worth trying.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub icon: IconName,
    /// The tint of its tile: a shade of the theme by its token's name ("violet", "claude").
    pub color: String,
    pub title: Text,
    pub text: Text,
    /// What Try It runs: an action by its name ("claude::ToggleClaude"); none — no button.
    pub action: Option<String>,
}
