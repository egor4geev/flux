use gpui::{App, Bounds, DisplayId, Pixels, Size, point, px, size};

use crate::base::components as ui;
use crate::welcome::ui::guide::Mode;
#[cfg(target_os = "macos")]
use crate::welcome::ui::guide::appkit;
use crate::workspace::Workspace;

/// The width and height of the window at 100 %; a larger interface scale makes it larger (up to the
/// screen).
const GUIDE: (f32, f32) = (740., 626.);

const WHATS_NEW: (f32, f32) = (660., 820.);

/// The window keeps this far from the edges of the screen's free part (the menu bar, the Dock).
const SCREEN_MARGIN: f32 = 16.;

/// The screen of the window in front, or of the first Flux window.
pub(in crate::welcome::ui::guide) fn front_display(cx: &mut App) -> Option<DisplayId> {
    let window = cx.active_window().or_else(|| {
        cx.windows()
            .into_iter()
            .find(|window| window.downcast::<Workspace>().is_some())
    })?;
    window
        .update(cx, |_, window, cx| {
            window.display(cx).map(|display| display.id())
        })
        .ok()
        .flatten()
}

/// The free part of a screen (without the menu bar and the Dock), from its top left corner, in
/// points.
pub(in crate::welcome::ui::guide) fn free_room(
    display: Option<DisplayId>,
    cx: &App,
) -> Bounds<Pixels> {
    #[cfg(target_os = "macos")]
    if let Some((x, y, width, height)) = appkit::visible_frame(display.map(u32::from)) {
        return Bounds {
            origin: point(px(x as f32), px(y as f32)),
            size: size(px(width as f32), px(height as f32)),
        };
    }
    // Without AppKit's answer: the whole screen under a menu bar.
    let screen = display
        .and_then(|id| cx.find_display(id))
        .or_else(|| cx.primary_display())
        .map(|display| display.bounds().size)
        .unwrap_or(size(px(1440.), px(900.)));
    Bounds {
        origin: point(px(0.), px(ui::TITLE_BAR_HEIGHT)),
        size: size(screen.width, screen.height - px(ui::TITLE_BAR_HEIGHT)),
    }
}

/// The window's size in points at interface `scale`: the size of what it shows times the scale, but within
/// the screen's free part.
pub(in crate::welcome::ui::guide) fn window_size(
    mode: Mode,
    scale: f32,
    room: Size<Pixels>,
) -> Size<Pixels> {
    let (width, height) = match mode {
        Mode::Guide => GUIDE,
        Mode::WhatsNew => WHATS_NEW,
    };
    let fit =
        |want: f32, room: Pixels| px(want.min(f32::from(room) - 2. * SCREEN_MARGIN).max(320.));
    size(
        fit(width * scale, room.width),
        fit(height * scale, room.height),
    )
}
