use std::ops::Range;
use std::sync::Arc;

use tree_sitter::Tree;

use crate::model::injection::Layer;
use crate::model::language::Language;
use crate::model::syntax::InFlight;
use crate::services::stores::GrammarParser;

pub struct Syntax {
    pub(in crate::model::syntax) language: Arc<Language>,
    /// The latest tree, edited to match the current text. It may be stale (edits made after the
    /// parse), but its node offsets have already been shifted.
    pub(in crate::model::syntax) tree: Option<Tree>,
    /// The embedded documents of the latest parse, edited like the tree; parents before children.
    pub(in crate::model::syntax) layers: Vec<Layer>,
    /// The bytes of the current text edited since the last job's snapshot: where the next job
    /// looks for injections again (with the places where the tree changed).
    pub(in crate::model::syntax) edited: Vec<Range<usize>>,
    /// The next job looks for injections everywhere: the first parse, the languages changed, a
    /// job was lost with its edits.
    pub(in crate::model::syntax) reinject: bool,
    /// The number of `\n` in the current text, if known. Always known when there is a tree: edits
    /// use it to tell whether ropey lines match tree-sitter lines.
    pub(in crate::model::syntax) newlines: Option<usize>,
    /// The text has changed since the snapshot of the last job (or there have been no jobs yet).
    pub(in crate::model::syntax) dirty: bool,
    /// Text version: the number of edits since creation.
    pub(in crate::model::syntax) version: u64,
    pub(in crate::model::syntax) job: Option<InFlight>,
    /// The parser kept between jobs, so memory isn't reallocated for each one. A WebAssembly
    /// grammar's parser isn't kept here: a job takes it from the language's pool and gives it back
    /// ([`crate::services::stores`]).
    pub(in crate::model::syntax) parser: Option<GrammarParser>,
    /// The same for the embedded documents of grammars built into Flux.
    pub(in crate::model::syntax) layer_parser: Option<GrammarParser>,
}
