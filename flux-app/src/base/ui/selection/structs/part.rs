use std::ops::Range;

use crate::base::api::Joint;

/// A text's part in a copy.
pub(in crate::base::ui::selection) struct Part<'a> {
    pub(in crate::base::ui::selection) text: &'a str,
    pub(in crate::base::ui::selection) joint: Joint,
    pub(in crate::base::ui::selection) marker: Option<&'a str>,
    pub(in crate::base::ui::selection) range: Option<Range<usize>>,
}
