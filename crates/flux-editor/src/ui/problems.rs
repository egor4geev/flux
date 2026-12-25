//! The Problems panel (⌘6): an island under the editor with the problems of the project or of the
//! file in front, by file. A click, or ↵, goes to the code; the bulb of a row shows the context
//! actions there; a menu hands the problem to the agent. The arrows of the header, and F2 while
//! the panel is open, go through the list from the caret. A server that is starting or has
//! stopped says so here: an empty list is no promise that the code is fine.

/// The structs, one per file.
mod structs {
    pub(super) mod list_view;
    pub(super) mod panel_menu;
    pub(super) mod problems_panel;
    pub(super) mod seen_document;
    pub(super) mod server_card;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    mod header;
    mod list;
    mod menus;
    pub(super) mod panel_keys;
    mod problems_panel;
    pub(super) mod server_cards;
}

pub use implementations::panel_keys::init;
pub use structs::problems_panel::ProblemsPanel;

use implementations::panel_keys::{
    CopyMessage, FocusEditor, Hide, JumpToSource, SelectFirst, SelectLast, SelectNext,
    SelectPrevious, ShowActions,
};
use implementations::server_cards::{busy_server, server_cards, starting_server};
use structs::list_view::ListView;
use structs::panel_menu::PanelMenu;
use structs::seen_document::SeenDocument;
use structs::server_card::ServerCard;
