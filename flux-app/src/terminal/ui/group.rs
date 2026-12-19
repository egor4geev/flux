//! A terminal tab: one or more terminals, split side by side or one above another. The same group
//! sits either in the terminal panel or among the editor tabs (a tab can be dragged between them);
//! it splits panes, closes them (asking first if a command is running), and moves focus between
//! them.
//!
//! The panes form a tree: a split holds terminals or further splits along one axis, each with its
//! share of the space. A divider between two neighbors can be dragged; closing a pane gives its
//! share to the rest, and a split left with one child dissolves into its parent.

/// The structs, one per file.
mod structs {
    pub(super) mod dragged_divider;
    pub(super) mod terminal_group;
}
/// The code: the methods and trait impls of the types (named as their files; `DraggedTerminal`
/// is the api's), and the question before a running command is terminated.
mod implementations {
    mod dragged_divider;
    mod dragged_terminal;
    mod terminal_group;
    pub(super) mod terminate_confirmation;
}

pub(crate) use implementations::terminate_confirmation::confirm_terminate;
use structs::dragged_divider::DraggedDivider;
pub(crate) use structs::terminal_group::TerminalGroup;
