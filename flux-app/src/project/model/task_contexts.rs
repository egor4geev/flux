//! Contexts (part 10.3), as Tasks & Contexts in JetBrains: the window's open tabs — documents with
//! their carets and scroll, pictures, Claude's chats in the editor — kept under a name, so a task's
//! tabs come back when the user returns to the task.
//!
//! - Flux's own commands: Save Context… (a name), Load Context… (a popup of the project's contexts,
//!   newest first, ⌘⌫ deletes one), Clear Context (⌥⇧X, as in JetBrains).
//! - Plugins switch them with `contexts.switch(save, load)` ([`switch_for_plugin`]): their keys are
//!   kept apart from other plugins' and the user's, under the titles they give.
//! - Switching saves the open tabs, closes them — documents with unsaved changes, Claude's sessions
//!   at work, terminals, diffs and merges stay — and opens the other context's: documents read in
//!   the background, chats resumed from their transcripts.
//!
//! Contexts live in their own file, `~/Library/Application Support/flux/contexts.json`
//! (`FLUX_CONTEXTS_FILE`; in a scenario without it — in memory only), by project: an older Flux
//! rewrites `projects.json` from its own structure and would drop them there.

/// The structs, one per file.
mod structs {
    pub(super) mod context_list;
    pub(super) mod saved;
}
/// Methods and trait implementations by type, free functions by purpose.
mod implementations {
    mod context_list;
    pub(super) mod context_switching;
    pub(super) mod storage;
}

pub(crate) use crate::project::api::{SavedChat, Tabs};
pub(crate) use implementations::context_switching::init;
pub(crate) use implementations::context_switching::remove_for_plugin;
pub(crate) use implementations::context_switching::switch_for_plugin;
use implementations::context_switching::switch_to;
pub(crate) use implementations::context_switching::workspace_actions;
use implementations::storage::{find, load, now, put, remove};
use structs::context_list::ContextList;
use structs::saved::Saved;
