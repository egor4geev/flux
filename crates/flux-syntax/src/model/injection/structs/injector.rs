use std::collections::VecDeque;
use std::ops::Range;

use crate::model::injection::{Layer, NewState};
use crate::services::stores::GrammarParser;

/// The layers' part of a parse job: after the document's tree, finds the injections in it and
/// parses them, then the injections in those, and so on. Resumable: a parse within a budget stops
/// before a layer it can't finish (or mustn't parse on the UI thread) and the background run goes
/// on from there.
pub(crate) struct Injector {
    /// The layers before the job, edited to match its text.
    pub(in crate::model::injection) old: Vec<Layer>,
    /// Where the text changed since the old trees were parsed; `None` — look everywhere (the
    /// first parse, the languages changed).
    pub(in crate::model::injection) edited: Option<Vec<Range<usize>>>,
    pub(in crate::model::injection) new: Vec<Layer>,
    /// For each new layer: the old one it continues, and its parse.
    pub(in crate::model::injection) state: Vec<NewState>,
    /// The new layers to parse (when needed) and look into, in order: parents before children.
    pub(in crate::model::injection) queue: VecDeque<usize>,
    /// The document's own injections are found.
    pub(in crate::model::injection) started: bool,
    /// The parser of the layers of grammars built into Flux, kept between jobs. A WebAssembly
    /// grammar's layer takes a parser from its language's pool for its parse ([`crate::services::stores`]).
    pub(in crate::model::injection) parser: Option<GrammarParser>,
}
