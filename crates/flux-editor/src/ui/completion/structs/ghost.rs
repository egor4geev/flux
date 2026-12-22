use gpui::UniformListScrollHandle;

use crate::model::completion::{ItemList, Match};
use crate::ui::completion::Placement;

/// A menu that closed, as it was last drawn: kept while it fades out ([`Leaving`]).
///
/// [`Leaving`]: flux_base::motion::Leaving
pub(in crate::ui::completion) struct Ghost {
    pub(in crate::ui::completion) list: ItemList,
    pub(in crate::ui::completion) matches: Vec<Match>,
    pub(in crate::ui::completion) selected: usize,
    pub(in crate::ui::completion) scroll: UniformListScrollHandle,
    pub(in crate::ui::completion) placement: Placement,
}
