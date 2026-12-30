use std::sync::atomic::Ordering;

use alacritty_terminal::event::{Event, EventListener};

use crate::api::TerminalEvent;
use crate::services::terminal::Listener;

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        let shared = &self.0;
        // A display has no program: what its text asks of a terminal (a title, the clipboard, an
        // answer) is for nobody.
        if shared.sender.get().is_none()
            && !matches!(
                event,
                Event::Wakeup | Event::MouseCursorDirty | Event::CursorBlinkingChange
            )
        {
            return;
        }
        match event {
            Event::Wakeup | Event::MouseCursorDirty | Event::CursorBlinkingChange => shared.wake(),
            Event::Title(title) => shared.send(TerminalEvent::Title(Some(title))),
            Event::ResetTitle => shared.send(TerminalEvent::Title(None)),
            Event::Bell => shared.send(TerminalEvent::Bell),
            Event::ClipboardStore(_, text) => shared.send(TerminalEvent::Clipboard(text)),
            // Reading the clipboard through OSC 52 is off: a program can't see what was copied.
            Event::ClipboardLoad(..) => {}
            Event::ColorRequest(index, format) => {
                let rgb = shared.palette.lock().unwrap().requested(index);
                shared.write(format(rgb.into()));
            }
            Event::PtyWrite(text) => shared.write(text),
            Event::TextAreaSizeRequest(format) => {
                let size = *shared.size.lock().unwrap();
                shared.write(format(size.window_size()));
            }
            Event::ChildExit(status) => {
                #[cfg(unix)]
                shared.end_rest();
                shared.ended.store(true, Ordering::Release);
                *shared.exit_code.lock().unwrap() = status.code();
            }
            Event::Exit => {
                shared.ended.store(true, Ordering::Release);
                let code = *shared.exit_code.lock().unwrap();
                shared.send(TerminalEvent::Exit(code));
            }
        }
    }
}
