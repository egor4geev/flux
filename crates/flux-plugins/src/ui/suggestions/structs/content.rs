use crate::ui::suggestions::{Links, Suggestion};

/// What the banner says, as it was last drawn: kept for its exit (an installed plugin's banner
/// leaves with its last progress).
#[derive(Clone)]
pub(in crate::ui::suggestions) struct Content {
    pub(in crate::ui::suggestions) suggestion: Suggestion,
    pub(in crate::ui::suggestions) text: String,
    pub(in crate::ui::suggestions) links: Links,
}
