use std::rc::Rc;

use crate::model::wrap::{Gap, PlacedGap};

/// The gaps of a view, over the rows its text takes.
#[derive(Debug, Clone, Default)]
pub struct Gaps {
    /// By line; none inside the lines another one hides.
    pub(in crate::model::wrap) list: Rc<[Gap]>,
    /// Where each of them is among the rows.
    pub(in crate::model::wrap) placed: Vec<PlacedGap>,
}
