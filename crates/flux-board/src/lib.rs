//! Per-chat boards. No native page is created until the host asks for the active document.

pub mod actions;
pub mod api;

mod model {
    pub mod enums {
        pub mod access_decision;
        pub mod freshness;
        pub mod gallery_date_group;
        pub mod gallery_project_filter;
        pub mod gallery_wall_row;
        pub mod placement;
        pub mod placement_preference;
        pub(in crate::model) mod request_state;
        pub mod request_step;
    }
    pub mod structs {
        pub mod annotation_draft;
        pub mod approved_get;
        pub mod board;
        pub mod board_access;
        pub mod board_annotation;
        pub(in crate::model) mod board_request;
        pub mod deck;
        pub mod gallery_data_freshness;
        pub mod gallery_filters;
        pub mod gallery_match;
        pub mod gallery_packed_card;
        pub mod gallery_project_option;
        pub mod gallery_search_entry;
        pub mod gallery_snippet;
        pub mod gallery_wall_layout;
        pub mod live_arbiter;
        pub mod request_answer;
        pub mod request_queue;
        pub mod saved_board;
        pub mod saved_deck;
        pub mod standalone_session;
        pub mod stretch_target;
    }
    pub(crate) mod implementations {
        pub(crate) mod annotations;
        mod board;
        pub(crate) mod board_access;
        pub(crate) mod board_text;
        pub(crate) mod deck;
        pub mod gallery_dates;
        pub mod gallery_filter;
        pub mod gallery_filters;
        pub mod gallery_layout;
        pub(crate) mod geometry;
        mod live_arbiter;
        mod request_queue;
        pub(crate) mod sha256;
        pub mod standalone_session;
    }
}

mod ui {
    pub mod gallery;
    pub mod panel;
    pub mod standalone;
}

mod services {
    pub(crate) mod fetch;
    #[cfg(any(test, feature = "scenario"))]
    pub mod gallery_fixtures;
    pub mod permissions;
    pub mod storage;
}

pub use api::gallery::{
    BoardCategory, BoardSnapshotLoader, GalleryEvent, GallerySort, GalleryViewMode,
    GalleryWhenFilter, ListColumn, SavedBoardSummary, SnapshotBytes, SnapshotRequest,
};
pub use api::standalone::{
    StandaloneChatTarget, StandaloneEvent, StandalonePageBounds, StandaloneRefreshStatus,
};
pub use api::{
    BoardHostEvent, BoardNetworkAction, BoardNetworkView, BoardPermissionScope, BoardPoint,
    BoardQuestion, BoardSource, LogicalRect, NetworkIssue, PendingNetworkRequest, StoredBoard,
    SurfaceGeometry, SurfaceKey, SurfaceMode,
};
pub use flux_web::{Command, Document, Event, PreviewTarget};
pub use model::enums::{
    freshness::Freshness, placement::Placement, placement_preference::PlacementPreference,
};
pub use model::implementations::annotations::{
    MAX_ANNOTATION_BYTES, MAX_STAGED_ANNOTATIONS, content_rect, format_board_annotations_message,
    format_spot_coords, normalized_to_stage_local, point_to_normalized, popover_position,
    preview_evidence, sanitize_annotation_text,
};
pub use model::implementations::board_access::redact_url_for_display;
pub use model::implementations::deck::PREVIEW_ID;
pub use model::implementations::geometry::{
    NARROW_THUMBNAIL_THRESHOLD, THUMBNAIL_HEIGHT, THUMBNAIL_WIDTH, WIDE_CHAT_THRESHOLD,
};
pub use model::structs::approved_get::ApprovedGet;
pub use model::structs::{
    annotation_draft::AnnotationDraft, board::Board, board_annotation::BoardAnnotation, deck::Deck,
    live_arbiter::LiveBoardArbiter, request_answer::RequestAnswer, request_queue::RequestQueue,
    saved_board::SavedBoard, saved_deck::SavedDeck, stretch_target::StretchTarget,
};
pub use model::{
    enums::{access_decision::AccessDecision, request_step::RequestStep},
    structs::board_access::BoardAccess,
};
pub use services::permissions::{BoardPermissionsStore, SharedSites};
pub use services::storage::BoardStore;
pub use ui::panel::{
    BoardCommand, BoardCommandCallback, BoardHostCallback, BoardRenderContext, BoardViewState,
    CloseConfirm, CloseConfirmReason, FlingDrag, SplitDrag, StretchDrag, board_surface_color,
    render_ghost, render_menu, render_open_board, render_split_handle, render_thumbnail,
};

/// Saved-boards gallery (3.2): contracts, pure filtering/packing logic, and virtualized gpui view.
pub mod gallery {
    pub use super::api::gallery::{
        BoardCategory, BoardSnapshotLoader, GalleryEvent, GallerySort, GalleryViewMode,
        GalleryWhenFilter, ListColumn, SavedBoardSummary, SnapshotBytes, SnapshotRequest,
    };
    pub use super::model::enums::gallery_date_group::GalleryDateGroup;
    pub use super::model::enums::gallery_project_filter::GalleryProjectFilter;
    pub use super::model::enums::gallery_wall_row::GalleryWallRow;
    pub use super::model::implementations::gallery_dates::{
        board_count_label, data_freshness, date_group, date_group_label, day_diff, format_date,
        matches_when, now_unix_seconds, show_data_row, when_filter_label,
    };
    pub use super::model::implementations::gallery_filter::{
        build_search_index, extract_snippet, filter_and_sort, filter_and_sort_indexed,
        find_case_insensitive, unique_agents, unique_projects,
    };
    pub use super::model::implementations::gallery_layout::{
        DEFAULT_ROW_HEIGHT, MAX_ROW_HEIGHT, MIN_ROW_HEIGHT, clamp_row_height, pack_wall,
        step_wall_vertical, wall_pad_x,
    };
    pub use super::model::structs::gallery_data_freshness::GalleryDataFreshness;
    pub use super::model::structs::gallery_filters::GalleryFilters;
    pub use super::model::structs::gallery_match::GalleryMatch;
    pub use super::model::structs::gallery_packed_card::GalleryPackedCard;
    pub use super::model::structs::gallery_project_option::GalleryProjectOption;
    pub use super::model::structs::gallery_search_entry::GallerySearchEntry;
    pub use super::model::structs::gallery_snippet::GallerySnippet;
    pub use super::model::structs::gallery_wall_layout::GalleryWallLayout;
    #[cfg(any(test, feature = "scenario"))]
    pub use super::services::gallery_fixtures::{
        DEMO_NOW_UNIX, FixtureSnapshotLoader, demo_boards, stress_boards,
    };
    pub use super::ui::gallery::{
        BoardGallery, Cancel, Confirm, FocusSearch, OpenFullScreen, SelectDown, SelectFirst,
        SelectLast, SelectLeft, SelectRight, SelectUp, ZoomIn, ZoomOut, ZoomReset, init,
    };
}

/// Standalone full-screen board viewing without chat (3.3).
pub mod standalone {
    pub use super::api::standalone::{
        StandaloneChatTarget, StandaloneEvent, StandalonePageBounds, StandaloneRefreshStatus,
    };
    pub use super::model::implementations::standalone_session::{
        build_refresh_prompt, fit_phone_frame,
    };
    pub use super::model::structs::standalone_session::StandaloneSession;
    pub use super::ui::standalone::{
        Back, FirstBoard, LastBoard, MenuConfirm, MenuDown, MenuUp, NextBoard, PrevBoard,
        RequestRefresh, StandaloneBoard, StandaloneHandoff, ToggleBar, init,
    };
}
