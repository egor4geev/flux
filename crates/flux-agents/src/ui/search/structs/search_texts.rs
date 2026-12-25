use std::collections::HashMap;
use std::rc::Rc;

use flux_agent::EntryId;

/// The texts of the agent's answers, as drawn: read once, not at each key of the query. A long
/// chat has thousands of them.
#[derive(Default)]
pub(crate) struct SearchTexts {
    /// By entry: the length of the answer they were read from (an answer only grows), the texts.
    pub(in crate::ui::search) read: HashMap<EntryId, (usize, Rc<[String]>)>,
}
