//! Navigation and refactoring through the language server: go to definition (cmd-b, cmd-click),
//! find usages (alt-f7), reformat (cmd-alt-l), rename (shift-f6), and back / forward along the
//! jumps (cmd-[ / cmd-]). Handled at the Workspace level: results may be in other files.
//!
//! Keys follow the JetBrains macOS keymap: cmd-b on a definition itself shows its usages, as
//! there.

/// The structs, one per file.
mod structs {
    pub(super) mod nav_state;
    pub(super) mod place;
    pub(super) mod request;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod definitions_and_usages;
    pub(super) mod jumps;
    pub(super) mod nav_state;
    pub(super) mod navigation_keys;
    pub(super) mod reformatting;
    pub(super) mod renaming;
    pub(super) mod request;
    pub(super) mod server_requests;
}

pub(crate) use implementations::jumps::jump;
pub use implementations::navigation_keys::FindUsages;
pub use implementations::navigation_keys::GoToDefinition;
pub use implementations::navigation_keys::NavigateBack;
pub use implementations::navigation_keys::NavigateForward;
pub use implementations::navigation_keys::ReformatCode;
pub use implementations::navigation_keys::RenameSymbol;
pub use implementations::navigation_keys::actions;
pub use implementations::navigation_keys::cmd_click;
pub use implementations::navigation_keys::init;
pub(crate) use implementations::reformatting::server_edits;
pub(crate) use implementations::renaming::canonical;
pub(crate) use implementations::server_requests::error_message;
pub(crate) use implementations::server_requests::word_at;
pub use structs::nav_state::NavState;
pub(crate) use structs::place::Place;
pub(crate) use structs::request::Request;

use implementations::definitions_and_usages::{find_usages, go_to_definition};
use implementations::jumps::{HISTORY_LIMIT, current_place, go_to_place};
use implementations::reformatting::reformat;
use implementations::renaming::rename_symbol;
use implementations::server_requests::{report, symbol_at};
