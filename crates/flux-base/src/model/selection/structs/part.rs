use std::ops::Range;

use crate::api::Joint;

/// A text's part in a copy.
pub(in crate::model::selection) struct Part<'a> {
    pub(in crate::model::selection) text: &'a str,
    pub(in crate::model::selection) joint: Joint,
    pub(in crate::model::selection) marker: Option<&'a str>,
    pub(in crate::model::selection) range: Option<Range<usize>>,
}
