use crate::editor::model::completion::Source;

impl Source {
    pub(in crate::editor) fn triggers(&self, c: char) -> bool {
        self.triggers.iter().any(|trigger| trigger.chars().eq([c]))
    }
}
