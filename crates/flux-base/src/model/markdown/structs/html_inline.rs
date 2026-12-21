use crate::model::markdown::Tag;

/// An inline HTML element in a document: the tag, and where its content ends (`None` for an
/// element without content and for a closing tag).
pub(in crate::model::markdown) struct HtmlInline {
    pub(in crate::model::markdown) tag: Tag,
    pub(in crate::model::markdown) close: Option<(usize, usize)>,
}
