//! Virtualized gpui gallery view: filter toolbar, justified card wall, sortable table list,
//! inline quick-preview overlay, and lazy snapshot cache.

mod enums {
    pub(super) mod gallery_menu_action;
    pub(super) mod gallery_menu_item;
    pub(super) mod gallery_menu_kind;
    pub(super) mod preview_motion;
    pub(super) mod snapshot_entry;
}
mod structs {
    pub(super) mod board_gallery;
    pub(super) mod gallery_menu_state;
    pub(super) mod gallery_motion;
    pub(super) mod gallery_undo_banner;
    pub(super) mod moving_card;
    pub(super) mod snapshot_cache;
    pub(super) mod snapshot_cache_key;
}
mod implementations {
    pub(super) mod board_gallery;
    pub(super) mod empty;
    pub(super) mod gallery_motion;
    pub(super) mod keys;
    pub(super) mod list;
    pub(super) mod menus;
    pub(super) mod moving_card;
    pub(super) mod snapshots;
    pub(super) mod toolbar;
    pub(super) mod viewer;
    pub(super) mod viewer_card;
    pub(super) mod wall;
}

pub(crate) use implementations::empty::agent_mark;
pub use implementations::keys::{
    Cancel, Confirm, FocusSearch, OpenFullScreen, SelectDown, SelectFirst, SelectLast, SelectLeft,
    SelectRight, SelectUp, ZoomIn, ZoomOut, ZoomReset, init,
};
pub(crate) use implementations::snapshots::decode_snapshot_bytes;
pub use structs::board_gallery::BoardGallery;
