//! The language servers' state (part 10.5), as JetBrains IDEs' Language Services widget: a project
//! the server couldn't load (rust-analyzer's `experimental/serverStatus`) shows in the status bar
//! and as a notification; a click on the status opens the popup of the window's servers with
//! Restart, Stop or Start, Configure and the log.
//!
//! The popup opens above the status item (the palette's "Language Server: Show Servers" opens it
//! there too, or in the middle of the window when the item isn't drawn): a row per server — its
//! language's icon, the name, what it is doing ("Running · 3 files", "Indexing 42 %", "Failed to
//! load workspaces." in the warning or error color) and its buttons; ↑↓ choose a row, ↵ restarts
//! (or starts) it, ⌘F2 stops it (JetBrains' Stop), ⌘, configures it, ⌘L shows its log, Esc closes. The log is the server's stderr and messages
//! ([`flux_lsp::ServerLog`]), written to a file under the temporary directory and opened in a tab
//! read-only (an open tab of it takes the fresh text).

/// The enums, one per file.
mod enums {
    pub(super) mod row_state;
    pub(super) mod tone;
}
/// The structs, one per file.
mod structs {
    pub(super) mod crossfade;
    pub(super) mod row_motion;
    pub(super) mod server_row;
    pub(super) mod servers_popup;
    pub(super) mod status_ui;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod crossfade;
    pub(super) mod motion_keys;
    pub(super) mod problem_notifications;
    pub(super) mod row_motion;
    pub(super) mod row_state;
    pub(super) mod server_log;
    pub(super) mod servers_popup;
    pub(super) mod status_item;
    pub(super) mod status_keys;
}

pub(crate) use enums::row_state::RowState;
pub(crate) use implementations::motion_keys::key_of;
pub(crate) use implementations::problem_notifications::is_problem_of;
pub(crate) use implementations::problem_notifications::plain_message;
pub(crate) use implementations::problem_notifications::problem_notification;
pub(crate) use implementations::status_item::clickable_status;
pub use implementations::status_item::toggle;
pub use implementations::status_keys::ConfigureSelected;
pub use implementations::status_keys::Confirm;
pub use implementations::status_keys::Dismiss;
pub use implementations::status_keys::LogSelected;
pub use implementations::status_keys::SelectNext;
pub use implementations::status_keys::SelectPrevious;
pub use implementations::status_keys::ShowServers;
pub use implementations::status_keys::StopSelected;
pub use implementations::status_keys::init;
pub use implementations::status_keys::workspace_actions;
pub(crate) use structs::crossfade::Crossfade;
pub(crate) use structs::server_row::ServerRow;
pub use structs::servers_popup::ServersPopup;
pub(crate) use structs::status_ui::StatusUi;

use enums::tone::Tone;
#[cfg(test)]
use implementations::server_log::log_path;
use implementations::server_log::show_log;
use implementations::servers_popup::{ANCHOR_GAP, WIDTH};
use structs::row_motion::RowMotion;
