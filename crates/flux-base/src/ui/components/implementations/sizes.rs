//! The sizes of the design system: radii, gaps, bars, buttons, dialogs.

use gpui::Window;

/// Corner radii: keys and badges · buttons, fields, rows · cards · islands · overlay windows. A
/// nested radius = the outer radius − the inset (island 12, a row with a 6 inset → 6).
pub const RADIUS_XS: f32 = 4.;

pub const RADIUS_SM: f32 = 6.;

pub const RADIUS_MD: f32 = 8.;

pub const RADIUS_LG: f32 = 12.;

pub const RADIUS_XL: f32 = 16.;

/// The gap between islands and from the islands to the window edge.
pub const GAP: f32 = 8.;

/// The window title bar (macOS traffic lights, project, buttons) and the status bar live on the
/// frame, with no island.
pub const TITLE_BAR_HEIGHT: f32 = 40.;

pub const STATUS_BAR_HEIGHT: f32 = 28.;

/// Icon button and toggle.
pub const ICON_BUTTON_SIZE: f32 = 26.;

/// Dialogs and search windows open this far from the top of the window, under the title bar.
pub const DIALOG_TOP: f32 = TITLE_BAR_HEIGHT + 32.;

/// The margin a dialog keeps above the status bar; a dialog is never lower than the minimum.
const DIALOG_MARGIN: f32 = 16.;

const DIALOG_MIN_HEIGHT: f32 = 240.;

/// The height of a dialog under the title bar: its own, unless a small window — or a large interface
/// scale (part 10.4), which makes the window logically smaller — leaves less room above the status
/// bar.
pub fn dialog_height(preferred: f32, window: &Window) -> f32 {
    let room =
        f32::from(window.viewport_size().height) - DIALOG_TOP - STATUS_BAR_HEIGHT - DIALOG_MARGIN;
    preferred.min(room).max(DIALOG_MIN_HEIGHT)
}
