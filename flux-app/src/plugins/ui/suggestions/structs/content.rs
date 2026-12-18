use crate::plugins::ui::suggestions::{Links, Suggestion};

/// What the banner says, as it was last drawn: kept for its exit (an installed plugin's banner
/// leaves with its last progress).
#[derive(Clone)]
pub(in crate::plugins::ui::suggestions) struct Content {
    pub(in crate::plugins::ui::suggestions) suggestion: Suggestion,
    pub(in crate::plugins::ui::suggestions) text: String,
    pub(in crate::plugins::ui::suggestions) links: Links,
}
