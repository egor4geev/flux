use std::sync::atomic::Ordering;

use alacritty_terminal::event_loop::Msg;

use crate::api::TerminalEvent;
use crate::services::terminal::Shared;

impl Shared {
    pub(in crate::services::terminal) fn send(&self, event: TerminalEvent) {
        let _ = self.events.unbounded_send(event);
    }

    pub(in crate::services::terminal) fn wake(&self) {
        if !self.wakeup_pending.swap(true, Ordering::AcqRel) {
            self.send(TerminalEvent::Wakeup);
        }
    }

    pub(in crate::services::terminal) fn write(&self, text: String) {
        if let Some(sender) = self.sender.get()
            && !text.is_empty()
        {
            let _ = sender.send(Msg::Input(text.into_bytes().into()));
        }
    }
}
