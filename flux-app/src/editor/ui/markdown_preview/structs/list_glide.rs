use std::time::Instant;

use gpui::ListOffset;

/// A jump of the preview gliding ([`motion::SCROLL`]) — Page Up / Down, Space, ⌘↑ / ⌘↓, an
/// #anchor: `total` pixels from where it started, `done` of them behind. The list goes by steps
/// (its items are measured as they come into view) and a jump to a place lands on it (`target`)
/// at the end. `shown` is the scroll drawn last: another one means the wheel, the scrollbar or the
/// editor moved the list, and the glide gives way.
///
/// [`motion::SCROLL`]: crate::base::motion::SCROLL
pub(in crate::editor::ui::markdown_preview) struct ListGlide {
    pub(in crate::editor::ui::markdown_preview) total: f32,
    pub(in crate::editor::ui::markdown_preview) done: f32,
    pub(in crate::editor::ui::markdown_preview) target: Option<ListOffset>,
    pub(in crate::editor::ui::markdown_preview) since: Instant,
    pub(in crate::editor::ui::markdown_preview) shown: ListOffset,
}
