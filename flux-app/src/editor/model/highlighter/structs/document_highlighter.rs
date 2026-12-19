use std::cell::Cell;
use std::sync::Arc;
use std::time::Instant;

use flux_syntax::{HighlightMap, Language, Syntax};
use gpui::Task;

use crate::editor::model::highlighter::KeptLines;

pub struct Highlighter {
    /// The language from the file path, even if highlighting is off because of the file size.
    pub(in crate::editor::model::highlighter) language: Option<Arc<Language>>,
    /// [`flux_syntax::generation`] when the language was looked up: when plugins add or remove
    /// languages, the document looks its language up again ([`Highlighter::languages_changed`]).
    pub(in crate::editor::model::highlighter) generation: u64,
    pub(in crate::editor::model::highlighter) syntax: Option<Syntax>,
    /// capture → scope of the current theme, for the document's language and the embedded ones;
    /// they appear after the background parse that compiles their queries.
    pub(in crate::editor::model::highlighter) maps: Vec<HighlightMap>,
    /// The background parse. Dropping it cancels it: the tab was closed or the language changed.
    pub(in crate::editor::model::highlighter) parse_task: Option<Task<()>>,
    /// The tab was on screen since its tree last went (or since it opened): parses run. Until
    /// then edits are only noted, and the parse waits for the tab to be drawn ([`in_sight`]).
    ///
    /// [`in_sight`]: crate::editor::model::highlighter::implementations::parsing::in_sight
    pub(in crate::editor::model::highlighter) wanted: bool,
    /// When the editor was last drawn; `None` — never since its syntax was set up.
    pub(in crate::editor::model::highlighter) last_drawn: Option<Instant>,
    /// The lines the drawing last asked for (those on screen): `(first, end)`.
    pub(in crate::editor::model::highlighter) last_lines: Cell<(usize, usize)>,
    /// The colors of the lines around those last on screen, kept when the tree went: drawn until
    /// the new parse is in. An edit or a theme change drops them.
    pub(in crate::editor::model::highlighter) kept: Option<KeptLines>,
}
