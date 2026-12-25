use crate::base::icons::IconName;
use crate::welcome::ui::whats_new::{Text, Way};

/// A thing worth trying.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub icon: IconName,
    /// The tint of its tile: a shade of the theme by its token's name ("violet", "claude").
    pub color: String,
    pub title: Text,
    pub text: Text,
    /// What Try It does; none — no button.
    pub way: Option<Way>,
}
