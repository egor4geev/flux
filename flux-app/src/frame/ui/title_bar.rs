//! The parts of Flux's title bar that differ between macOS and Windows (part 10.9). Flux draws its
//! own title bar on a window whose system title bar is transparent (macOS) or absent (Windows).
//!
//! - **macOS**: the system's traffic lights sit at the left, in the room [`leading`] leaves for
//!   them (`ui_scale::traffic_lights` places them at the interface scale); the system's
//!   transparent title bar moves the window, and a double click acts as on any Mac title bar.
//! - **Windows**: the title bar is the window's caption. A menu button at the left opens the menu
//!   bar's menus in Flux's own popup (`app::menu::popup`); the window buttons — minimize, maximize
//!   or restore, close — sit at the right end, as Windows 11 draws them ([`window_buttons`]).
//!
//! On Windows gpui answers the system's question which part of the window is under the pointer
//! (`WM_NCHITTEST`, `handle_hit_test_msg` in gpui's `platform/windows/events.rs`) with the first
//! element marked with a `WindowControlArea` among those under the pointer — down to the first one
//! that blocks the mouse. `Drag` is the caption: Windows moves the window, maximizes or restores it
//! on a double click and shows the system menu on a right click — so Flux's own double click is
//! left out there. `Min`, `Max` and `Close` are the window buttons: Windows minimizes, maximizes
//! and closes as for its own buttons, and Windows 11 shows the snap layouts over `Max`. So the
//! caption blocks the mouse for what is beneath it ([`caption`]: a focusable root would otherwise
//! take the press and keep the window from moving), and everything clickable on it blocks the
//! mouse as well ([`clickable`]): it is then the window's client area, with its own clicks,
//! pointer and hover. On macOS none of this applies and nothing is marked.
//!
//! Which title bar is drawn is a value, [`KeyOs`](crate::base::keymap::KeyOs) (as for the keys), so the layouts are tested on a
//! Mac too, and a UI scenario shows the Windows one on a Mac ([`os`]).

/// The enums, one per file.
mod enums {
    pub(super) mod window_button;
}
/// The structs, one per file.
mod structs {
    pub(super) mod header_fit;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod branch_chip;
    pub(super) mod buttons;
    mod header_fit;
    pub(super) mod layout;
    mod window_button;
}

pub(crate) use enums::window_button::WindowButton;
pub(crate) use implementations::branch_chip::branch_chip;
pub(crate) use implementations::buttons::*;
pub(crate) use implementations::layout::*;
pub(crate) use structs::header_fit::HeaderFit;
