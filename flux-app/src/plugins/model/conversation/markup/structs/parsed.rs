use crate::base::prompt_input::{Look, Span};
use crate::plugins::model::conversation::markup::Kind;

/// The field's Markdown read: each character's look, and the spans with their kinds, in the
/// order they are found.
pub struct Parsed {
    pub each: Vec<Look>,
    pub spans: Vec<(Kind, Span)>,
}
