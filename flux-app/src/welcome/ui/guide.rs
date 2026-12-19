//! The guide's window and view: the slides and chapters, opening the window, moving between the
//! slides, and the heading and buttons the slides share.

/// The enums, one per file.
mod enums {
    pub(super) mod chapter;
    pub(super) mod mode;
    pub(super) mod slide;
    pub(super) mod start;
    pub(super) mod tour;
}
/// The structs, one per file: the guide's view, and AppKit's geometry for `msg_send!`.
mod structs {
    #[cfg(target_os = "macos")]
    pub(super) mod point;
    #[cfg(target_os = "macos")]
    pub(super) mod rect;
    #[cfg(target_os = "macos")]
    pub(super) mod size;
    pub(super) mod welcome_guide;
}
/// The code: the slides' and chapters' methods, the guide's actions and keys, opening its window,
/// the window's size on the screen, the guide's view, the shared heading and buttons, AppKit.
mod implementations {
    pub(super) mod actions_and_keys;
    /// AppKit: the screens' free parts, "Reduce motion", and moving the guide's window.
    #[cfg(target_os = "macos")]
    // `msg_send!` of objc 0.2 checks a `cargo-clippy` feature this crate doesn't declare.
    #[allow(unexpected_cfgs)]
    pub(super) mod appkit;
    mod chapter;
    pub(super) mod guide_opening;
    #[cfg(target_os = "macos")]
    mod point;
    #[cfg(target_os = "macos")]
    mod rect;
    pub(super) mod reduced_motion;
    pub(super) mod shared_elements;
    #[cfg(target_os = "macos")]
    mod size;
    pub(super) mod slide;
    mod tour;
    pub(super) mod welcome_guide;
    pub(super) mod window_geometry;
}

pub use enums::chapter::Chapter;
pub use enums::mode::Mode;
pub use enums::slide::Slide;
pub use enums::start::Start;
pub use enums::tour::Tour;
use implementations::actions_and_keys::{Close, CloseWindow, Next, Previous};
pub use implementations::actions_and_keys::{OpenGuide, ShowShortcuts, ShowWhatsNew, init};
#[cfg(target_os = "macos")]
use implementations::appkit;
use implementations::guide_opening::window_title;
pub use implementations::guide_opening::{open, startup};
pub use implementations::reduced_motion::reduce_motion;
pub use implementations::shared_elements::{cta_button, ghost_button, heading};
pub use implementations::slide::SLIDES;
pub use implementations::welcome_guide::{BAR_HEIGHT, CONTEXT};
pub use implementations::window_geometry::HEIGHT;
use implementations::window_geometry::{free_room, front_display, window_size};
#[cfg(target_os = "macos")]
use structs::point::Point;
#[cfg(target_os = "macos")]
use structs::rect::Rect;
#[cfg(target_os = "macos")]
use structs::size::Size;
pub use structs::welcome_guide::WelcomeGuide;
