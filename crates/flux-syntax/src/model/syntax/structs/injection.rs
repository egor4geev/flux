#[cfg(doc)]
use crate::model::syntax::Syntax;
use std::ops::Range;
use std::sync::Arc;

use crate::model::language::Language;

/// An embedded document ([`Syntax::injections`]): its language and the text it is made of.
#[derive(Debug, Clone, PartialEq)]
pub struct Injection {
    pub language: Arc<Language>,
    /// 1 for one in the document, 2 for one inside it…
    pub depth: usize,
    /// Byte ranges of the document's text.
    pub ranges: Vec<Range<usize>>,
}
