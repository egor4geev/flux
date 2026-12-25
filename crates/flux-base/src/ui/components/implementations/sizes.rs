//! The sizes of the design system: radii, gaps, bars, buttons, dialogs.

use gpui::{Styled, Window, px};

/// Corner radii: keys and tags · buttons, fields, rows · cards · islands · overlay windows. A nested
/// radius = the outer radius − the inset (island 14, a row with a 6 inset → 8).
pub const RADIUS_XS: f32 = 5.;

pub const RADIUS_SM: f32 = 8.;

pub const RADIUS_MD: f32 = 10.;

pub const RADIUS_LG: f32 = 14.;

pub const RADIUS_XL: f32 = 14.;

/// The corners of a menu and of a small popup: a compact list with a 6 inset, its rows → 6.
pub const RADIUS_POPUP: f32 = 12.;

/// The gap between islands and from the islands to the window edge.
pub const GAP: f32 = 9.;

/// The window title bar (macOS traffic lights, project, buttons) and the status bar live on the
/// frame, with no island.
pub const TITLE_BAR_HEIGHT: f32 = 48.;

pub const STATUS_BAR_HEIGHT: f32 = 29.;

/// The height of a button: an icon one (a square), a toggle, one with a label.
pub const ICON_BUTTON_SIZE: f32 = 28.;

/// A tall dialog begins under the title bar, no closer to it than this.
pub const DIALOG_TOP: f32 = TITLE_BAR_HEIGHT + 32.;

/// The margin a dialog keeps above the status bar; a dialog is never lower than the minimum.
const DIALOG_MARGIN: f32 = 16.;

const DIALOG_MIN_HEIGHT: f32 = 240.;

/// The height of a dialog in the middle of the window: its own, unless a small window — or a large interface
/// scale (part 10.4), which makes the window logically smaller — leaves less room above the status
/// bar.
pub fn dialog_height(preferred: f32, window: &Window) -> f32 {
    let room =
        f32::from(window.viewport_size().height) - DIALOG_TOP - STATUS_BAR_HEIGHT - DIALOG_MARGIN;
    preferred.min(room).max(DIALOG_MIN_HEIGHT)
}

/// `frame` as wide as `width` in every pass of the layout. A box's own width doesn't count in the pass that looks
/// for the smallest one, where the buttons of a dialog stand one under another; with a title exactly as wide as the
/// dialog the height found there was taken for the real one, and an empty strip stayed under the buttons. The
/// limits count in every pass.
pub fn dialog_width<E: Styled>(frame: E, width: f32) -> E {
    frame.w(px(width)).min_w(px(width)).max_w(px(width))
}
