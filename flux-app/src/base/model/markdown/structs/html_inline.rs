use crate::base::model::markdown::Tag;

/// An inline HTML element in a document: the tag, and where its content ends (`None` for an
/// element without content and for a closing tag).
pub(in crate::base::model::markdown) struct HtmlInline {
    pub(in crate::base::model::markdown) tag: Tag,
    pub(in crate::base::model::markdown) close: Option<(usize, usize)>,
}
