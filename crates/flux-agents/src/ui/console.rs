//! The Claude console (part «Пульт Claude», wiki Roadmap): the left island's tool window in place
//! of the project tree, as the commit window. It lists user folders (level 1) with active sessions,
//! nested level-2 subagents (`↳`), and collapsible `History (N)`, followed by collapsible "Now"
//! (all active sessions), "Recent" (the last 12 hours), "This Week" (older, within 7 days), "All"
//! (every session of this project; archived ones behind "Show archived") — and the subscription
//! limits at the bottom. A session's chat lives only in the editor's tabs; closing its tab doesn't
//! end the session ([`crate::AgentStore::console`]).

/// Enums, one per file.
mod enums {
    pub(super) mod folder_edit_kind;
    pub(super) mod waiting;
}
/// Structs, one per file.
mod structs {
    pub(super) mod agent_console;
    pub(super) mod dragged_console_session;
    pub(super) mod filter_agent;
    pub(super) mod folder_edit;
    pub(super) mod menu;
    pub(super) mod move_to_folder;
    pub(super) mod quick_permission;
    pub(super) mod shown;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod agent_console;
    pub(super) mod bindings;
    mod dragged_console_session;
    pub(super) mod folders_ui;
    mod header;
    pub(super) mod indicators;
    mod limits;
    mod menus;
    mod navigation;
    pub(super) mod rows;
    pub(super) mod subagent_ui;
    pub(super) mod timestamps;
    mod waiting_cards;
}

pub(crate) use crate::actions::{AnswerOption, PluginAction};
use enums::folder_edit_kind::FolderEditKind;
use enums::waiting::Waiting;
use implementations::agent_console::MAX_OPTIONS;
pub(crate) use implementations::bindings::ArchiveSelected;
use implementations::bindings::CONTEXT;
use implementations::bindings::CancelFolderEdit;
pub(crate) use implementations::bindings::CloseSelected;
use implementations::bindings::CollapseOrParent;
use implementations::bindings::ConfirmFolderEdit;
use implementations::bindings::DeleteSelectedFolder;
use implementations::bindings::EDIT_CONTEXT;
use implementations::bindings::ExpandOrChild;
pub(crate) use implementations::bindings::FocusFilter;
pub(crate) use implementations::bindings::Leave;
use implementations::bindings::NewSessionInSelectedFolder;
pub(crate) use implementations::bindings::NextQuestion;
pub(crate) use implementations::bindings::OpenSelected;
pub(crate) use implementations::bindings::OpenSelectedInTerminal;
pub(crate) use implementations::bindings::RenameSelected;
pub(crate) use implementations::bindings::SelectNext;
pub(crate) use implementations::bindings::SelectPrevious;
pub(crate) use implementations::bindings::ShowMenu;
pub(crate) use implementations::bindings::StopSelected;
pub use implementations::bindings::init;
use implementations::folders_ui::FOLDER_INDENT;
use implementations::indicators::aggregate_badges;
use implementations::indicators::hollow_dot;
use implementations::indicators::install_option;
use implementations::indicators::spinner_dot;
use implementations::rows::row_element_id;
use implementations::timestamps::under;
pub use structs::agent_console::AgentConsole;
use structs::dragged_console_session::DraggedConsoleSession;
use structs::filter_agent::FilterAgent;
use structs::folder_edit::FolderEdit;
use structs::menu::Menu;
use structs::move_to_folder::MoveToFolder;
use structs::quick_permission::QuickPermission;
use structs::shown::Shown;
