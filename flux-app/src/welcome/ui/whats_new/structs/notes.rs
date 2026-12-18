use crate::welcome::ui::whats_new::Item;

/// The notes of a version: when it came out and the few things worth trying in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Notes {
    /// "0.1.0".
    pub version: String,
    /// The release's date, "2026-10-15".
    pub date: String,
    pub items: Vec<Item>,
}
