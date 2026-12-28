//! Saved boards belong to the application. Each window keeps its own filters, page and focus.
mod structs {
    pub(super) mod library;
    pub(super) mod library_view;
    pub(super) mod page_access;
    pub(super) mod standalone_page;
}
mod implementations {
    mod chat;
    mod gallery;
    pub(super) mod library;
    mod page;
    mod permissions;
    mod saving;
}
pub(super) use implementations::library::{init, observe};
use structs::library::Library;
pub(super) use structs::library_view::LibraryView;
pub(super) use structs::page_access::PageAccess;
use structs::standalone_page::StandalonePage;
