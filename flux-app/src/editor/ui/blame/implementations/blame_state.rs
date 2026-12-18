use crate::editor::ui::blame::BlameState;

impl BlameState {
    /// The annotations are shown (or being read): the gutter has their column.
    pub fn is_on(&self) -> bool {
        self.annotations.is_some()
    }
}
