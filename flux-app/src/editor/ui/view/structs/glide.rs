use std::time::Instant;

/// A jump's scroll gliding to its place ([`motion::SCROLL`]): go to definition, Back, the next
/// match or problem, go to line, Page Down, ⌘↓. Typing, the caret's own autoscroll and the wheel
/// never glide. [`Editor::scroll`] is always what is on screen — the popups anchored to the text and
/// the hosts that keep two sides together read it — and the glide moves it a step each frame.
///
/// [`motion::SCROLL`]: crate::base::motion::SCROLL
/// [`Editor::scroll`]: crate::editor::Editor::scroll
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Glide {
    pub(crate) from: f32,
    /// Where the view is going: what the next jump, Page Down or the caret's autoscroll count
    /// from.
    pub(crate) to: f32,
    pub(crate) since: Instant,
    /// The offset drawn last. Another one in [`Editor::scroll`] means something else scrolled —
    /// the wheel, the scrollbar, a host keeping two sides together — and the glide gives way.
    ///
    /// [`Editor::scroll`]: crate::editor::Editor::scroll
    pub(crate) shown: f32,
}
