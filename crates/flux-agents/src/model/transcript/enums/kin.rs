use std::sync::Arc;

/// What the lines of a run have in common, to share one.
#[derive(Clone, PartialEq)]
pub(in crate::model::transcript) enum Kin {
    Look,
    Tasks,
    Plugin(Arc<str>),
    Thought,
    Alone,
}
