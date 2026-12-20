use std::ops::Range;

use crate::base::api::Joint;

/// A text's part in a copy.
pub(in crate::base::model::selection) struct Part<'a> {
    pub(in crate::base::model::selection) text: &'a str,
    pub(in crate::base::model::selection) joint: Joint,
    pub(in crate::base::model::selection) marker: Option<&'a str>,
    pub(in crate::base::model::selection) range: Option<Range<usize>>,
}
