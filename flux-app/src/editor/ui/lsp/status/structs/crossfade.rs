// --- Motion ---

/// A part of a popover that crossfades ([`motion::FADE`]) when what it shows changes — a server's
/// state, the country check's verdict — but not when it first shows: it comes with its popover.
/// `key` names what it shows (a state's kind, not its every percent). A candidate for
/// `crate::base::motion`.
///
/// [`motion::FADE`]: crate::base::motion::FADE
#[derive(Default)]
pub(crate) struct Crossfade {
    pub(in crate::editor::ui::lsp::status) shown: Option<u64>,
    pub(in crate::editor::ui::lsp::status) changes: usize,
}
