#[cfg(target_os = "macos")]
use super::mac as platform;
#[cfg(windows)]
use super::windows as platform;
use crate::{Command, Document, Event, NativePage, PageNotice};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

pub(super) fn receive(message: &str, tx: &async_channel::Sender<PageNotice>) {
    let event = match Event::decode(message) {
        Ok(Event::Fetch { id, url }) if url.len() <= 1024 => PageNotice::Fetch { id, url },
        Ok(Event::Ready) => PageNotice::Ready,
        Ok(Event::Error { message }) => PageNotice::Error(message),
        _ => return,
    };
    let _ = tx.try_send(event);
}

impl NativePage {
    /// Mount with input disabled until the owner receives Ready and installs a cutout.
    pub fn open(
        window: &impl HasWindowHandle,
        doc: &Document,
    ) -> Result<(Self, async_channel::Receiver<PageNotice>), &'static str> {
        let handle = window.window_handle().map_err(|_| "No native window")?;
        let (tx, rx) = async_channel::bounded(32);
        let page = match handle.as_raw() {
            #[cfg(target_os = "macos")]
            RawWindowHandle::AppKit(raw) => platform::mount(raw.ns_view, doc, tx)?,
            #[cfg(windows)]
            RawWindowHandle::Win32(raw) => platform::mount(raw.hwnd.get(), doc, tx)?,
            _ => return Err("Unsupported native window"),
        };
        Ok((page, rx))
    }
    /// Position in logical top-left coordinates. Scale includes the interface zoom.
    pub fn position(&self, rect: [f32; 4], scale: f32, radius: f32, interactive: bool) {
        let [x, y, w, h] = rect;
        if !rect.iter().all(|v| v.is_finite()) || !(0.1..=16.).contains(&scale) || w < 1. || h < 1.
        {
            self.hide();
            return;
        }
        platform::position(self, [x, y, w, h], scale, radius, interactive)
    }
    pub fn hide(&self) {
        platform::hide(self)
    }
    pub fn send(&self, command: Command<'_>) -> Result<(), &'static str> {
        platform::send(self, &command.encode()?)
    }
    /// Complete a resource requested by this page. IDs are local to the native view.
    pub fn respond(&self, id: u32, response: Option<&crate::PreviewResponse>) {
        platform::respond(self, id, response)
    }
    pub fn snapshot(&self) {
        platform::snapshot(self)
    }
}
impl Drop for NativePage {
    fn drop(&mut self) {
        platform::close(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn page_cannot_fabricate_an_answer_or_a_note() {
        let (tx, rx) = async_channel::bounded(4);
        for msg in [
            r#"{"flux":"answer","id":"x","choice":1}"#,
            r#"{"flux":"note","x":0,"y":0,"text":"x"}"#,
            "bad",
        ] {
            receive(msg, &tx);
        }
        assert!(rx.try_recv().is_err());
    }
}
