//! The editor's context menu (part 9.2): the right button over the text, ⇧F10 — the items of
//! JetBrains IDEs in their order (Show Context Actions, the clipboard, Copy Path/Reference ▸, Find
//! Usages, Refactor ▸, Go To ▸, Reformat Code, Claude ▸, Git ▸, Open In ▸), each with its
//! shortcut, then the plugins' items ([`crate::plugins::menus`], part 8.2). Over the gutter the right
//! button keeps its own menu (Annotate, [`crate::editor::blame`]).
//!
//! The right button moves the caret to the click unless it lands in the selection (the menu acts
//! on the selection then), as in JetBrains IDEs. A commit message and other fields without a file
//! get only the clipboard.

/// The enums, one per file.
mod enums {
    pub(super) mod group;
}
/// The structs, one per file.
mod structs {
    pub(super) mod facts;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod clipboard;
    pub(super) mod interaction;
    pub(super) mod menu_items;
}

pub(crate) use crate::editor::editor_menu::{
    CopyAbsolutePath, CopyFileName, CopyPathFromRoot, CopyReference, OpenInTerminal, RevealInFinder,
};
use enums::group::Group;
use implementations::clipboard::{copy, reference};
pub(crate) use implementations::interaction::{init, workspace_actions};
use implementations::menu_items::{build, facts};
use structs::facts::Facts;
