//! The start page and the empty editor (release 0.10.0, task 05).
//!
//! The start page ([`StartPage`]) stands over the whole window: a task for an agent with its
//! project, agent and mode, the chats to go on with, the recent projects. It is an entity of its
//! own, kept by the window, so an unsent task survives leaving the page. What it can't do itself —
//! open a project or a chat, start a session — it asks of the window with a [`StartPageEvent`]; the
//! window answers a sent task with [`StartPage::sent`] or [`StartPage::failed`].
//!
//! The empty editor ([`render_empty_editor`]) has no state: a file to open, a new chat, the
//! window's message, a low silhouette of the mountains.

/// The enums, one per file.
mod enums {
    pub(super) mod chat_state;
    pub(super) mod sending;
    pub(super) mod shelf;
    pub(super) mod start_page_event;
    pub(super) mod stop;
}
/// The structs, one per file.
mod structs {
    pub(super) mod agent_task;
    pub(super) mod chat_row;
    pub(super) mod page_menu;
    pub(super) mod page_window;
    pub(super) mod project_row;
    pub(super) mod start_page;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod chat_rows;
    pub(super) mod drawing;
    pub(super) mod empty_editor;
    pub(super) mod keys;
    pub(super) mod menus;
    pub(super) mod page_header;
    mod page_window;
    pub(super) mod paths;
    pub(super) mod sending;
    pub(super) mod shelves;
    pub(super) mod start_page;
    pub(super) mod stop;
    pub(super) mod task_card;
    pub(super) mod times;
}

pub(crate) use crate::frame::api::StartScreen;
pub(crate) use enums::start_page_event::StartPageEvent;
pub(crate) use implementations::empty_editor::render_empty_editor;
pub(crate) use implementations::paths::{display_name, shorten_path};
pub(crate) use structs::agent_task::AgentTask;
pub(crate) use structs::page_window::PageWindow;
pub(crate) use structs::start_page::StartPage;

use enums::chat_state::ChatState;
use enums::sending::Sending;
use enums::shelf::Shelf;
use enums::stop::Stop;
use structs::chat_row::ChatRow;
use structs::page_menu::PageMenu;
use structs::project_row::ProjectRow;
