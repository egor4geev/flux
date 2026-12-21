use gpui::{Pixels, Point, ScrollHandle};

/// The open row of reactions: for which message, where its ☺ was clicked.
pub(in crate::ui::conversation) struct Reacting {
    pub(in crate::ui::conversation::reactions) message: String,
    pub(in crate::ui::conversation::reactions) at: Point<Pixels>,
    /// All of them, as a grid.
    pub(in crate::ui::conversation::reactions) expanded: bool,
    pub(in crate::ui::conversation::reactions) scroll: ScrollHandle,
}
