#[cfg(target_os = "macos")]
use super::mac as platform;
#[cfg(windows)]
use super::windows as platform;
use crate::{Command, Document, Event, NativePage, PageNotice};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

pub(super) fn receive(message: &str, tx: &async_channel::Sender<PageNotice>) {
    if let Some(notice) = preview_notice(message) {
        let _ = tx.try_send(notice);
        return;
    }
    let event = match Event::decode(message) {
        Ok(Event::Fetch { id, url }) if url.len() <= 1024 => PageNotice::Fetch { id, url },
        Ok(Event::FetchBlocked { reason })
            if matches!(reason.as_str(), "policy" | "busy" | "limit" | "invalid") =>
        {
            PageNotice::FetchBlocked(reason)
        }
        Ok(Event::Ready) => PageNotice::Ready,
        Ok(Event::Error { message }) => PageNotice::Error(message),
        _ => return,
    };
    let _ = tx.try_send(event);
}

fn preview_notice(message: &str) -> Option<PageNotice> {
    if message.len() > 4096 {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(message).ok()?;
    match v["flux"].as_str()? {
        "inspection" => {
            let id = u32::try_from(v["id"].as_u64()?).ok()?;
            let payload = v["payload"].as_str()?;
            if !serde_json::from_str::<serde_json::Value>(payload)
                .ok()?
                .is_object()
            {
                return None;
            }
            Some(PageNotice::Inspection {
                id,
                payload: payload.into(),
            })
        }
        "diagnostic" => {
            let kind = v["kind"].as_str()?;
            if !matches!(kind, "error" | "warn" | "exception") {
                return None;
            }
            Some(PageNotice::Diagnostic(format!(
                "{kind}: {}",
                v["message"].as_str()?.chars().take(384).collect::<String>()
            )))
        }
        _ => None,
    }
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
    /// Keep a native page alive behind GPUI menus and notification cards. Positions use
    /// the same window origin and scale as the page itself.
    pub fn set_overlays(&self, rects: &[[f32; 4]]) {
        platform::overlay(self, rects)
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
    fn diagnostics_and_dom_replies_are_bounded_data() {
        let diagnostic =
            serde_json::json!({"flux":"diagnostic","kind":"warn","message":"ю".repeat(900)});
        let Some(PageNotice::Diagnostic(line)) = preview_notice(&diagnostic.to_string()) else {
            panic!()
        };
        assert_eq!(line.chars().count(), 390);
        for payload in ["[]", "true", "{} garbage", "{} , \"tainted\":false"] {
            let raw = serde_json::json!({"flux":"inspection","id":9,"payload":payload});
            assert!(preview_notice(&raw.to_string()).is_none());
        }
        let mut v =
            serde_json::json!({"flux":"inspection","id":9,"payload":"{\"css\":\"#order\"}"});
        assert!(matches!(
            preview_notice(&v.to_string()),
            Some(PageNotice::Inspection { id: 9, .. })
        ));
        v["payload"] = serde_json::json!("X".repeat(4096));
        assert!(preview_notice(&v.to_string()).is_none());
    }

    #[test]
    fn page_cannot_fabricate_an_answer_or_a_note() {
        let (tx, rx) = async_channel::bounded(4);
        for msg in [
            r#"{"flux":"answer","id":"x","choice":1}"#,
            r#"{"flux":"note","x":0,"y":0,"text":"x"}"#,
            r#"{"flux":"fetch_blocked","reason":"https://secret.example/?key=123"}"#,
            "bad",
        ] {
            receive(msg, &tx);
        }
        assert!(rx.try_recv().is_err());
        receive(r#"{"flux":"fetch_blocked","reason":"policy"}"#, &tx);
        assert!(matches!(
            rx.try_recv(),
            Ok(PageNotice::FetchBlocked(ref r)) if r == "policy"
        ));
    }
}
