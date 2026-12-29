//! Board UI components rendered inside a chat tab: open panel (side, full), floating corner
//! thumbnail with stretch and swipe-to-dismiss gestures, placement menu, resize split handle, and
//! exact stage geometry reporting for the native page host.

mod enums {
    pub(super) mod board_command;
    pub(super) mod close_confirm_reason;
}
mod structs {
    pub(super) mod board_render_context;
    pub(super) mod board_view_state;
    pub(super) mod cached_snapshot;
    pub(super) mod close_confirm;
    pub(super) mod fling_drag;
    pub(super) mod preview_form;
    pub(super) mod save_form;
    pub(super) mod split_drag;
    pub(super) mod stretch_drag;
}
mod implementations {
    pub(super) mod annotations_overlay;
    mod board_view_state;
    pub(super) mod close_confirm_bar;
    pub(super) mod header;
    pub(super) mod menu;
    pub(crate) mod network_bar;
    pub(super) mod preview_form;
    pub(super) mod rendering;
    pub(super) mod save_form;
    pub(super) mod split_handle;
    pub(super) mod stage;
    pub(super) mod thumbnail;
    mod transition;
}

pub use enums::board_command::BoardCommand;
pub use enums::close_confirm_reason::CloseConfirmReason;
pub(crate) use implementations::network_bar::{render_network_button, render_network_dialog};
pub use implementations::rendering::{
    board_surface_color, render_ghost, render_menu, render_open_board, render_split_handle,
    render_thumbnail,
};
pub use structs::board_render_context::BoardRenderContext;
pub use structs::board_view_state::{BoardCommandCallback, BoardHostCallback, BoardViewState};
use structs::cached_snapshot::CachedSnapshot;
pub use structs::close_confirm::CloseConfirm;
pub use structs::fling_drag::FlingDrag;
use structs::save_form::SaveForm;
pub use structs::split_drag::SplitDrag;
pub use structs::stretch_drag::StretchDrag;
