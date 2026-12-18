use gpui::Pixels;

use crate::base::notification_center::Entry;
use crate::frame::ui::notifications_panel::Look;

/// A row removed from the journal (⌫, ×, Clear All), kept for its exit as it looked: it fades out
/// in its place while the gap it leaves closes ([`motion::SMOOTH`](crate::base::motion::SMOOTH)) and the rows below glide up.
pub(in crate::frame::ui::notifications_panel) struct Removed {
    pub(in crate::frame::ui::notifications_panel) entry: Entry,
    pub(in crate::frame::ui::notifications_panel) look: Look,
    /// Its height in the list, the gap to close; `None` — it only fades (no rows are left).
    pub(in crate::frame::ui::notifications_panel) height: Option<Pixels>,
}
