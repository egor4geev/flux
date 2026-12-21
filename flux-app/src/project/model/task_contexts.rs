//! Contexts (part 10.3), as Tasks & Contexts in JetBrains: the window's open tabs — documents with
//! their carets and scroll, pictures, Claude's chats in the editor — kept under a name, so a task's
//! tabs come back when the user returns to the task.

/// The structs, one per file.
mod structs {
    pub(super) mod saved;
}
/// Free functions by purpose.
mod implementations {
    pub(super) mod context_list;
    pub(super) mod context_switching;
    pub(super) mod storage;
}

pub(crate) use crate::project::api::{SavedChat, Tabs};
pub(in crate::project) use implementations::context_list::{context, detail, refilter};
pub(in crate::project) use implementations::context_switching::{plugin_key, user_key};
#[cfg(test)]
pub(in crate::project) use implementations::storage::{
    context_json, key, parse_list, tests::saved,
};
pub(in crate::project) use implementations::storage::{find, load, now, put, remove};
pub(in crate::project) use structs::saved::Saved;
