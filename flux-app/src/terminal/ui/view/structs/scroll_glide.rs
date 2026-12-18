use std::time::Instant;

/// A jump through the scrollback gliding there (`crate::base::motion::SCROLL`): ⇧PgUp/PgDn, ⌘Home/End,
/// the next match. The view steps through the lines on the way, the grid drawn the rest of a line
/// off in between. Output and typing never glide: new output keeps the view on its lines (the
/// glide goes on to the same lines), typing (the live screen) and the wheel end it.
pub(in crate::terminal::ui::view) struct ScrollGlide {
    /// Display offsets (lines back from the live screen): where the screen was, where it goes.
    pub(in crate::terminal::ui::view) from: f32,
    pub(in crate::terminal::ui::view) to: usize,
    pub(in crate::terminal::ui::view) since: Instant,
    /// The display offset the glide set last.
    pub(in crate::terminal::ui::view) last: usize,
}
