use std::time::Duration;

use gpui::Context;

use crate::app::services::memory_status::MemoryStatus;
use crate::base::settings;

/// How often the value is read while the item shows.
pub(in crate::app::services::memory_status) const TICK: Duration = Duration::from_secs(5);

impl MemoryStatus {
    /// The timer runs while the setting is on; off, the value is dropped and the item goes.
    pub(in crate::app::services::memory_status) fn follow_setting(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let on = settings::memory_in_status_bar(cx);
        if on == self.timer.is_some() {
            return;
        }
        if !on {
            self.timer = None;
            self.bytes = None;
            cx.notify();
            return;
        }
        self.timer = Some(cx.spawn(async move |this, cx| {
            loop {
                let read = this.update(cx, |this, cx| {
                    let bytes = flux_platform::memory::of_pid(std::process::id());
                    if bytes != this.bytes {
                        this.bytes = bytes;
                        cx.notify();
                    }
                });
                if read.is_err() {
                    return;
                }
                cx.background_executor().timer(TICK).await;
            }
        }));
    }
}
