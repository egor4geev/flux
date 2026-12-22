use gpui::App;

#[cfg(target_os = "macos")]
use crate::app::model::system_shortcuts::window_server;

/// Front Row's shortcut.
#[cfg(target_os = "macos")]
const FRONT_ROW: std::ffi::c_int = 73;

/// ⌘Esc as the window server stores it: Escape's virtual key code and the Command flag.
#[cfg(target_os = "macos")]
const ESCAPE_KEY_CODE: u16 = 53;

#[cfg(target_os = "macos")]
const COMMAND_FLAG: u64 = 1 << 20;

/// Flux turned the shortcut off: it turns it on when it quits.
#[cfg(target_os = "macos")]
static TURNED_OFF: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Frees ⌘Esc now and gives it back when Flux quits.
pub fn init(cx: &mut App) {
    claim();
    cx.on_app_quit(|_| {
        release();
        async {}
    })
    .detach();
}

/// Turns Front Row's shortcut off while it holds ⌘Esc; a window coming forward calls it again.
/// Never in a scenario or a test: the shortcut is the user's own system's.
#[cfg(target_os = "macos")]
pub fn claim() {
    use std::sync::atomic::Ordering;
    if cfg!(test) || std::env::var_os("FLUX_SCENARIO").is_some() {
        return;
    }
    let Some(server) = window_server() else {
        return;
    };
    // SAFETY: the window server's functions as SkyLight exports them, with valid out-pointers.
    unsafe {
        if !(server.is_enabled)(FRONT_ROW) {
            return;
        }
        let (mut character, mut key_code, mut modifiers) = (0u16, 0u16, 0u64);
        let read = (server.value)(FRONT_ROW, &mut character, &mut key_code, &mut modifiers);
        if read != 0 || key_code != ESCAPE_KEY_CODE || modifiers != COMMAND_FLAG {
            return;
        }
        if (server.set_enabled)(FRONT_ROW, false) == 0 {
            TURNED_OFF.store(true, Ordering::Relaxed);
            log::info!("macOS shortcut {FRONT_ROW} (Front Row, ⌘Esc) turned off while Flux runs");
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub fn claim() {}

/// Turns back on what [`claim`] turned off.
#[cfg(target_os = "macos")]
fn release() {
    if !TURNED_OFF.swap(false, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    if let Some(server) = window_server() {
        // SAFETY: as in `claim`.
        unsafe { (server.set_enabled)(FRONT_ROW, true) };
    }
}

#[cfg(not(target_os = "macos"))]
fn release() {}
