//! Per-chat boards. No native page is created until the host asks for the active document.

pub mod actions;
pub mod api;

mod model {
    pub mod enums {
        pub mod freshness;
        pub mod placement;
        pub mod placement_preference;
    }
    pub mod structs {
        pub mod board;
        pub mod deck;
        pub mod live_arbiter;
        pub mod saved_board;
        pub mod saved_deck;
        pub mod stretch_target;
    }
    pub(crate) mod implementations {
        mod board;
        pub(crate) mod deck;
        pub(crate) mod geometry;
        mod live_arbiter;
    }
}

mod ui {
    pub mod panel;
}

pub use api::{
    BoardHostEvent, BoardPoint, BoardQuestion, LogicalRect, SurfaceGeometry, SurfaceKey,
    SurfaceMode,
};
pub use flux_web::{Command, Document, Event};
pub use model::enums::{
    freshness::Freshness, placement::Placement, placement_preference::PlacementPreference,
};
pub use model::implementations::geometry::{
    NARROW_THUMBNAIL_THRESHOLD, THUMBNAIL_HEIGHT, THUMBNAIL_WIDTH, WIDE_CHAT_THRESHOLD,
};
pub use model::structs::{
    board::Board, deck::Deck, live_arbiter::LiveBoardArbiter, saved_board::SavedBoard,
    saved_deck::SavedDeck, stretch_target::StretchTarget,
};
pub use ui::panel::{
    BoardCommand, BoardCommandCallback, BoardHostCallback, BoardRenderContext, BoardViewState,
    FlingDrag, SplitDrag, StretchDrag, board_surface_color, render_ghost, render_menu,
    render_open_board, render_split_handle, render_thumbnail,
};
