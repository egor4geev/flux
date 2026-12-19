use std::time::Instant;

use crate::base::markdown::Block;
use crate::editor::diagnostics::Diagnostic;

/// What a popup shows, kept for its exit: drawn again from it while it fades out.
pub(in crate::editor::ui::hover) struct Content {
    /// The popup's id, and how many blocks of each kind it had: another — the content changed.
    pub(in crate::editor::ui::hover) key: (usize, usize, usize, usize),
    pub(in crate::editor::ui::hover) link_blocks: Vec<Block>,
    pub(in crate::editor::ui::hover) diagnostics: Vec<Diagnostic>,
    pub(in crate::editor::ui::hover) blocks: Vec<Block>,
    /// When the documentation and the link's tooltip came into a popup already showing something:
    /// they fade in ([`motion::FADE`]).
    ///
    /// [`motion::FADE`]: crate::base::motion::FADE
    pub(in crate::editor::ui::hover) blocks_since: Option<Instant>,
    pub(in crate::editor::ui::hover) link_since: Option<Instant>,
}
