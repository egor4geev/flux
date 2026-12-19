use std::sync::Arc;

use gpui::EntityId;
use regex::Regex;

/// A pattern a plugin set.
pub(in crate::base::model::links) struct Pattern {
    /// The hub of the window whose plugin set it.
    pub(in crate::base::model::links) store: EntityId,
    pub(in crate::base::model::links) plugin: Arc<str>,
    pub(in crate::base::model::links) id: String,
    pub(in crate::base::model::links) regex: Regex,
    pub(in crate::base::model::links) tooltip: bool,
}
