use std::sync::Arc;

use gpui::EntityId;
use regex::Regex;

/// A pattern a plugin set.
pub(in crate::model::links) struct Pattern {
    /// The hub of the window whose plugin set it.
    pub(in crate::model::links) store: EntityId,
    pub(in crate::model::links) plugin: Arc<str>,
    pub(in crate::model::links) id: String,
    pub(in crate::model::links) regex: Regex,
    pub(in crate::model::links) tooltip: bool,
}
