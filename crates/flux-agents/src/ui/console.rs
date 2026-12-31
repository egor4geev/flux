//! The Claude console (part «Пульт Claude», wiki Roadmap): the left island's tool window in place
//! of the project tree, as the commit window. It lists user folders with their active sessions,
//! nested subagents (`↳`) and a collapsible `History (N)`, then "Now" — the active sessions in no
//! folder with the history of the last week — and the subscription limits at the bottom. Every
//! session of the project, the archived ones too, is in the "Sessions" popup ([`crate::history`]). A session's chat lives only in the editor's tabs; closing its tab doesn't
//! end the session ([`crate::AgentStore::console`]).

/// Enums, one per file.
mod enums {
    pub(super) mod folder_edit_kind;
    pub(super) mod quick_answer;
    pub(super) mod waiting;
}
/// Structs, one per file.
mod structs {
    pub(super) mod agent_console;
    pub(super) mod dragged_console_session;
    pub(super) mod filter_agent;
    pub(super) mod folder_edit;
    pub(super) mod live_row;
    pub(super) mod live_strips;
    pub(super) mod menu;
    pub(super) mod move_to_folder;
    pub(super) mod quick_permission;
    pub(super) mod row_face;
    pub(super) mod shown;
    pub(super) mod shown_strip;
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
    pub(super) mod live_strips;
    pub(super) mod menus;
    mod navigation;
    mod onboarding;
    pub(super) mod quick_permission;
    pub(super) mod rows;
    pub(super) mod session_rows;
    pub(super) mod timestamps;
    pub(super) mod waiting_cards;
}

pub(crate) use crate::actions::{AnswerOption, PluginAction, PressLiveButton};
use enums::folder_edit_kind::FolderEditKind;
use enums::quick_answer::QuickAnswer;
use enums::waiting::Waiting;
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
use implementations::indicators::aggregate_badges;
use implementations::indicators::install_option;
use implementations::indicators::spinner_dot;
pub use implementations::menus::folder_submenu;
use implementations::rows::row_element_id;
use implementations::timestamps::under;
use implementations::waiting_cards::{MAX_OPTIONS, compact_answer};
pub use structs::agent_console::AgentConsole;
use structs::dragged_console_session::DraggedConsoleSession;
use structs::filter_agent::FilterAgent;
use structs::folder_edit::FolderEdit;
use structs::live_row::LiveRow;
use structs::live_strips::LiveStrips;
use structs::menu::Menu;
use structs::move_to_folder::MoveToFolder;
use structs::quick_permission::QuickPermission;
use structs::row_face::RowFace;
use structs::shown::Shown;
use structs::shown_strip::ShownStrip;
