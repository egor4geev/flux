/// What a scrollbar an editor has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::editor::ui::scrollbar) enum Kind {
    /// A document (a tab, the preview of Find in Files, a side of a diff): the lane with marks,
    /// the thumbs, the problems widget.
    Document,
    /// A commit message field or a plugin form's code field: a thin thumb over the text.
    Field,
}
