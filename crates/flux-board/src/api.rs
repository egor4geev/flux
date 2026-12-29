//! Host integration contracts: window-logical stage geometry, surface lifecycle, and board events.

mod traits {
    pub mod board_snapshot_loader;
}

mod enums {
    pub mod board_category;
    pub mod board_host_event;
    pub mod board_network_action;
    pub mod board_permission_scope;
    pub mod gallery_event;
    pub mod gallery_sort;
    pub mod gallery_view_mode;
    pub mod gallery_when_filter;
    pub mod list_column;
    pub mod network_issue;
    pub mod standalone_chat_target;
    pub mod standalone_event;
    pub mod standalone_refresh_status;
    pub mod surface_mode;
}
mod structs {
    pub mod board_network_view;
    pub mod board_point;
    pub mod board_question;
    pub mod board_source;
    pub mod logical_rect;
    pub mod network_grant_summary;
    pub mod pending_network_request;
    pub mod saved_board_summary;
    pub mod snapshot_bytes;
    pub mod snapshot_request;
    pub mod standalone_page_bounds;
    pub mod stored_board;
    pub mod surface_geometry;
    pub mod surface_key;
}
mod implementations {
    mod board_category;
    mod board_network_view;
    mod board_permission_scope;
    mod logical_rect;
    mod saved_board_summary;
    mod surface_geometry;
}

pub use enums::board_host_event::BoardHostEvent;
pub use enums::board_network_action::BoardNetworkAction;
pub use enums::board_permission_scope::BoardPermissionScope;
pub use enums::network_issue::NetworkIssue;
pub use enums::surface_mode::SurfaceMode;
pub use structs::board_network_view::BoardNetworkView;
pub use structs::board_point::BoardPoint;
pub use structs::board_question::BoardQuestion;
pub use structs::board_source::BoardSource;
pub use structs::logical_rect::LogicalRect;
pub use structs::network_grant_summary::NetworkGrantSummary;
pub use structs::pending_network_request::PendingNetworkRequest;
pub use structs::stored_board::StoredBoard;
pub use structs::surface_geometry::SurfaceGeometry;
pub use structs::surface_key::SurfaceKey;

pub mod gallery {
    pub use super::enums::board_category::BoardCategory;
    pub use super::enums::gallery_event::GalleryEvent;
    pub use super::enums::gallery_sort::GallerySort;
    pub use super::enums::gallery_view_mode::GalleryViewMode;
    pub use super::enums::gallery_when_filter::GalleryWhenFilter;
    pub use super::enums::list_column::ListColumn;
    pub use super::structs::saved_board_summary::SavedBoardSummary;
    pub use super::structs::snapshot_bytes::SnapshotBytes;
    pub use super::structs::snapshot_request::SnapshotRequest;
    pub use super::traits::board_snapshot_loader::BoardSnapshotLoader;
}

pub mod standalone {
    pub use super::enums::standalone_chat_target::StandaloneChatTarget;
    pub use super::enums::standalone_event::StandaloneEvent;
    pub use super::enums::standalone_refresh_status::StandaloneRefreshStatus;
    pub use super::structs::standalone_page_bounds::StandalonePageBounds;
}
