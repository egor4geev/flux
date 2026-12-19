use std::sync::Mutex;

use gpui::{AnyWindowHandle, WindowKind, WindowOptions};

use crate::app::services::scenario::{keep_panels_off_the_keyboard, let_the_mouse_through};

/// The window the steps go to: the one opened (or brought forward) last; see [`target`].
pub(in crate::app::services::scenario) static TARGET: Mutex<Option<AnyWindowHandle>> =
    Mutex::new(None);

/// The next steps go to this window: a window just opened, or brought forward.
pub fn target(window: AnyWindowHandle) {
    *TARGET.lock().unwrap() = Some(window);
}

/// A window has just opened: the steps go to it, and in the background the mouse goes through it
/// ([`let_the_mouse_through`]).
pub fn window_opened(window: AnyWindowHandle) {
    target(window);
    if background() {
        let_the_mouse_through();
    }
}

/// Flux pretends to be launched from the Dock or the Finder (`FLUX_SCENARIO_FINDER`): no project
/// from the current directory.
pub fn launched_from_finder() -> bool {
    std::env::var_os("FLUX_SCENARIO").is_some()
        && std::env::var_os("FLUX_SCENARIO_FINDER").is_some_and(|value| !value.is_empty())
}

/// The title bars are Windows' (`FLUX_SCENARIO_TITLE_BAR=windows`): what the author sees in a
/// Windows VM, shot on a Mac ([`crate::frame::title_bar::os`]).
pub fn windows_title_bar() -> bool {
    std::env::var_os("FLUX_SCENARIO").is_some()
        && std::env::var("FLUX_SCENARIO_TITLE_BAR").is_ok_and(|value| value == "windows")
}

/// With `FLUX_SCENARIO` the window is a pop-up panel above all other windows: the app the author is
/// working in can't cover it, and frames get drawn.
/// The scenario runs in the background (`FLUX_SCENARIO_BACKGROUND`): Flux doesn't make itself the
/// active app, so the keys the user types keep going to the app they work in (the harness doesn't
/// activate it either). The window still floats above the others and draws.
pub fn background() -> bool {
    std::env::var_os("FLUX_SCENARIO").is_some()
        && std::env::var_os("FLUX_SCENARIO_BACKGROUND").is_some_and(|value| !value.is_empty())
}

pub fn window_options(options: WindowOptions) -> WindowOptions {
    if std::env::var_os("FLUX_SCENARIO").is_none() {
        return options;
    }
    let background = background();
    if background {
        keep_panels_off_the_keyboard();
    }
    WindowOptions {
        kind: WindowKind::PopUp,
        // In the background the window doesn't become key ([`keep_panels_off_the_keyboard`]).
        focus: options.focus && !background,
        ..options
    }
}
