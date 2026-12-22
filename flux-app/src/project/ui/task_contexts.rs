//! Commands and picker for the project's task contexts.
//!
//! - Flux's own commands: Save Context… (a name), Load Context… (a popup of the project's contexts,
//!   newest first, ⌘⌫ deletes one), Clear Context (⌥⇧X, as in JetBrains).
//! - Plugins switch them with `contexts.switch(save, load)` ([`switch_for_plugin`]): their keys are
//!   kept apart from other plugins' and the user's, under the titles they give.
//! - Switching saves the open tabs, closes them — documents with unsaved changes, Claude's sessions
//!   at work, terminals, diffs and merges stay — and opens the other context's: documents read in
//!   the background, chats resumed from their transcripts.

/// The structs, one per file.
mod structs {
    pub(super) mod context_list;
}
/// Methods and trait implementations by type, free functions by purpose.
mod implementations {
    mod context_list;
    pub(super) mod context_switching;
}

pub(crate) use implementations::context_switching::init;
pub(crate) use implementations::context_switching::remove_for_plugin;
pub(crate) use implementations::context_switching::switch_for_plugin;
use implementations::context_switching::switch_to;
pub(crate) use implementations::context_switching::workspace_actions;
use structs::context_list::ContextList;
