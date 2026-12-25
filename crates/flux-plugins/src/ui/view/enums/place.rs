/// Whose strips and content are drawn: they keep the distances of Flux's own windows of the kind.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::ui::view) enum Place {
    /// An island, or a side of a large window.
    Island,
    /// A tab or a large window: a line parts its strips from the content.
    Window,
    Dialog,
    /// A block of Settings.
    Settings,
}
