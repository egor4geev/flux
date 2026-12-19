use std::time::{Duration, Instant};

use crate::base::ui::notifications::{Notification, Shown};

/// A card's text that changes again within this long of its last change is a live one (a counter,
/// the file being read): it just changes, without fading in anew each time.
pub(in crate::base::ui::notifications) const LIVE_TEXT: Duration = Duration::from_millis(600);

impl Shown {
    /// The card is about to show `next` in place: what changes fades in anew.
    pub(in crate::base::ui::notifications) fn note_changes(&mut self, next: &Notification) {
        let now = Instant::now();
        if next.kind != self.notification.kind {
            self.kind_changed = Some(now);
        }
        if next.title != self.notification.title || next.body != self.notification.body {
            let live = self
                .text_at
                .is_some_and(|at| now.duration_since(at) < LIVE_TEXT);
            self.text_changed = (!live).then_some(now);
            self.text_at = Some(now);
        }
    }
}
