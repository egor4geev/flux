//! The system's scroller settings on macOS.

use gpui::App;

#[cfg(feature = "scenario")]
use crate::editor::services::scrollbar::scenario_always;

// --- macOS ---

/// macOS shows overlay scroll bars (General → Show scroll bars: automatically, with a trackpad, or
/// when scrolling): the thumbs show only while the editor scrolls or the mouse is over them. With
/// legacy ones (a mouse, or "Always") they always show — IntelliJ follows the same setting. Windows
/// hides them the same way unless Settings → Accessibility → Visual effects → "Always show
/// scrollbars" is on.
pub(in crate::editor::ui::scrollbar) fn overlay_scrollers(cx: &App) -> bool {
    #[cfg(feature = "scenario")]
    if scenario_always() {
        return false;
    }
    system::overlay_scrollers(cx)
}

/// "Click in the scroll bar to: Jump to the spot that's clicked" (otherwise a click pages).
pub(in crate::editor::ui::scrollbar) fn click_jumps() -> bool {
    system::click_jumps()
}

#[cfg(target_os = "macos")]
#[allow(unexpected_cfgs)] // `msg_send!` of objc 0.2 checks a `cargo-clippy` feature.
mod system {
    use std::ffi::CStr;

    use objc::runtime::{NO, Object};
    use objc::{class, msg_send, sel, sel_impl};

    pub fn overlay_scrollers(_: &gpui::App) -> bool {
        // SAFETY: a class method of AppKit's NSScroller without arguments, returning NSInteger.
        let style: isize = unsafe { msg_send![class!(NSScroller), preferredScrollerStyle] };
        // NSScrollerStyleOverlay.
        style == 1
    }

    pub fn click_jumps() -> bool {
        const KEY: &CStr = c"AppleScrollerPagingBehavior";
        // SAFETY: NSUserDefaults is thread-safe; the key is a NUL-terminated UTF-8 string turned
        // into an autoreleased NSString.
        unsafe {
            let defaults: *mut Object = msg_send![class!(NSUserDefaults), standardUserDefaults];
            let key: *mut Object = msg_send![class!(NSString), stringWithUTF8String: KEY.as_ptr()];
            let on: objc::runtime::BOOL = msg_send![defaults, boolForKey: key];
            on != NO
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod system {
    use std::cell::Cell;
    use std::time::{Duration, Instant};

    /// How long an answer of the system's setting stands: gpui asks WinRT anew at each call, and
    /// every editor's scroll bar asks at every frame.
    const RECHECK: Duration = Duration::from_secs(2);

    thread_local! {
        static ASKED: Cell<Option<(Instant, bool)>> = const { Cell::new(None) };
    }

    /// Windows' "Always show scrollbars" is off (gpui reads it).
    pub fn overlay_scrollers(cx: &gpui::App) -> bool {
        let now = Instant::now();
        if let Some((asked, hide)) = ASKED.get()
            && now.duration_since(asked) < RECHECK
        {
            return hide;
        }
        let hide = cx.should_auto_hide_scrollbars();
        ASKED.set(Some((now, hide)));
        hide
    }

    /// A click in the track pages, as Windows' own scroll bars do.
    pub fn click_jumps() -> bool {
        false
    }
}
