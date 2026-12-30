//! Links in terminal output: with ⌘ held, a URL or a file location under the mouse is underlined
//! and the pointer becomes a hand; ⌘-click opens it — a file in the editor at its line and column,
//! a directory in the file tree, a URL in the browser ([`TerminalViewEvent::OpenLink`]). A hosted
//! output (the run panel) is there to be read, not typed into: its links need no ⌘.
//!
//! What counts as a link is the terminal's business ([`flux_term::Terminal::link_at`]: OSC 8
//! hyperlinks, URLs, `path:line:col` and the like in the text). Here a path is resolved against the
//! shell's directory, then the project; only an existing file or directory becomes a link. While
//! the mouse stays on the hovered link, nothing is looked up again; a click always looks at what is
//! under it now, so a link that scrolled away with new output is never opened.
//!
//! [`TerminalViewEvent::OpenLink`]: crate::api::TerminalViewEvent::OpenLink

/// The structs, one per file.
mod structs {
    pub(super) mod hovered_link;
    pub(super) mod link_state;
}
/// The code: the methods of the hovered link (named as its file), the mouse over the output, and
/// the check of a link's target on disk.
mod implementations {
    mod hovered_link;
    pub(super) mod link_hover;
    pub(super) mod link_resolution;
}

pub(crate) use implementations::link_hover::{
    click, cmd_click, modifiers_changed, mouse_left, mouse_moved,
};
use implementations::link_resolution::resolve;
use structs::hovered_link::HoveredLink;
pub(crate) use structs::link_state::LinkState;
