//! Mouse reports for programs that asked for them (vim with `mouse=a`, htop, tmux), and the wheel
//! on the alternate screen.

/// The enums, one per file.
mod enums {
    pub(super) mod mouse_action;
    pub(super) mod mouse_button;
}
/// The structs, one per file.
mod structs {
    pub(super) mod mouse_event;
}
/// The code: the methods of the types above (named as their files) and the mouse reports.
mod implementations {
    mod mouse_button;
    pub(super) mod mouse_reports;
}

pub use enums::mouse_action::MouseAction;
pub use enums::mouse_button::MouseButton;
pub use implementations::mouse_reports::{alternate_scroll, encode, is_reported};
pub use structs::mouse_event::MouseEvent;
