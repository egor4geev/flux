use crate::base::ui::markdown::Tag;

/// An inline HTML element in a document: the tag, and where its content ends (`None` for an
/// element without content and for a closing tag).
pub(in crate::base::ui::markdown) struct HtmlInline {
    pub(in crate::base::ui::markdown) tag: Tag,
    pub(in crate::base::ui::markdown) close: Option<(usize, usize)>,
}
