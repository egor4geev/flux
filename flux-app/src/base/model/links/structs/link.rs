use std::ops::Range;
use std::sync::Arc;

use gpui::EntityId;

/// A plugin's link found in a text.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Link {
    /// Bytes of the text it was found in.
    pub range: Range<usize>,
    pub plugin: Arc<str>,
    pub pattern: String,
    pub text: String,
    pub tooltip: bool,
    /// The hub of the window whose plugin set the pattern.
    pub(in crate::base::model::links) store: EntityId,
}
