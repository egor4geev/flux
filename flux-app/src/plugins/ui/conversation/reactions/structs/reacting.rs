use gpui::{Pixels, Point, ScrollHandle};

/// The open row of reactions: for which message, where its ☺ was clicked.
pub(in crate::plugins::ui::conversation) struct Reacting {
    pub(in crate::plugins::ui::conversation::reactions) message: String,
    pub(in crate::plugins::ui::conversation::reactions) at: Point<Pixels>,
    /// All of them, as a grid.
    pub(in crate::plugins::ui::conversation::reactions) expanded: bool,
    pub(in crate::plugins::ui::conversation::reactions) scroll: ScrollHandle,
}
