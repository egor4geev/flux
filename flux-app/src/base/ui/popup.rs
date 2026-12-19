//! Popups at a text position in the editor (the completion menu, hover): where the position is on
//! screen, which side of its line a popup goes to, and the popup surface itself. Also where a quick
//! list of the window goes ([`where_the_work_is`]: the ⌃V menu, branches, usages).

/// The enums, one per file.
mod enums {
    pub(super) mod side;
}
/// The structs, one per file.
mod structs {
    pub(super) mod anchor;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod placement;
    pub(super) mod popup_origins;
    pub(super) mod popup_panel;
}

pub use enums::side::Side;
pub use implementations::placement::POPUP_GAP;
pub use implementations::placement::WINDOW_MARGIN;
pub use implementations::placement::anchor;
pub use implementations::placement::side;
pub use implementations::placement::space;
pub use implementations::popup_origins::caret_point;
pub use implementations::popup_origins::where_the_work_is;
pub use implementations::popup_origins::window_middle;
pub use implementations::popup_panel::panel;
pub use structs::anchor::Anchor;
