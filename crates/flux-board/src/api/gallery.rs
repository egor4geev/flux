//! Public contracts of the board gallery (storage 3.1 ↔ gallery 3.2 ↔ host).

mod enums {
    pub mod board_category;
    pub mod gallery_event;
    pub mod gallery_sort;
    pub mod gallery_view_mode;
    pub mod gallery_when_filter;
    pub mod list_column;
}
mod structs {
    pub mod saved_board_summary;
    pub mod snapshot_bytes;
    pub mod snapshot_request;
}
mod traits {
    pub mod board_snapshot_loader;
}
mod implementations {
    mod board_category;
    mod saved_board_summary;
}

pub use enums::board_category::BoardCategory;
pub use enums::gallery_event::GalleryEvent;
pub use enums::gallery_sort::GallerySort;
pub use enums::gallery_view_mode::GalleryViewMode;
pub use enums::gallery_when_filter::GalleryWhenFilter;
pub use enums::list_column::ListColumn;
pub use structs::saved_board_summary::SavedBoardSummary;
pub use structs::snapshot_bytes::SnapshotBytes;
pub use structs::snapshot_request::SnapshotRequest;
pub use traits::board_snapshot_loader::BoardSnapshotLoader;
