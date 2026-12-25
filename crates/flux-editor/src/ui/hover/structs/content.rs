use std::time::Instant;

use crate::diagnostics::Diagnostic;
use crate::model::code_actions::ServerFix;
use flux_base::markdown::Block;

/// What a popup shows, kept for its exit: drawn again from it while it fades out.
pub(in crate::ui::hover) struct Content {
    /// The popup's id, and how many blocks of each kind it had: another — the content changed.
    pub(in crate::ui::hover) key: (usize, usize, usize, usize, usize),
    pub(in crate::ui::hover) link_blocks: Vec<Block>,
    pub(in crate::ui::hover) diagnostics: Vec<Diagnostic>,
    pub(in crate::ui::hover) fixes: Vec<Option<ServerFix>>,
    pub(in crate::ui::hover) blocks: Vec<Block>,
    pub(in crate::ui::hover) loading: bool,
    /// When the documentation and the link's tooltip came into a popup already showing something:
    /// they fade in ([`motion::FADE`]).
    ///
    /// [`motion::FADE`]: flux_base::motion::FADE
    pub(in crate::ui::hover) blocks_since: Option<Instant>,
    pub(in crate::ui::hover) link_since: Option<Instant>,
}
