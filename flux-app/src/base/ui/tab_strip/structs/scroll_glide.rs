use std::time::Instant;

use gpui::Pixels;

/// The strip scrolling to a tab: from and to (the scroll offset), since when, and the offset it
/// set last (another one means a scroll by hand, which stops it).
pub(in crate::base::ui::tab_strip) struct ScrollGlide {
    pub(in crate::base::ui::tab_strip) from: Pixels,
    pub(in crate::base::ui::tab_strip) to: Pixels,
    pub(in crate::base::ui::tab_strip) since: Instant,
    pub(in crate::base::ui::tab_strip) last: Pixels,
}
