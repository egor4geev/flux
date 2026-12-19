use gpui::UniformListScrollHandle;

use crate::editor::model::completion::{ItemList, Match};
use crate::editor::ui::completion::Placement;

/// A menu that closed, as it was last drawn: kept while it fades out ([`Leaving`]).
///
/// [`Leaving`]: crate::base::motion::Leaving
pub(in crate::editor::ui::completion) struct Ghost {
    pub(in crate::editor::ui::completion) list: ItemList,
    pub(in crate::editor::ui::completion) matches: Vec<Match>,
    pub(in crate::editor::ui::completion) selected: usize,
    pub(in crate::editor::ui::completion) scroll: UniformListScrollHandle,
    pub(in crate::editor::ui::completion) placement: Placement,
}
