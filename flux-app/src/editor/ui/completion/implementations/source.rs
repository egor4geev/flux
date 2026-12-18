use crate::editor::ui::completion::Source;

impl Source {
    pub(in crate::editor::ui::completion) fn triggers(&self, c: char) -> bool {
        self.triggers.iter().any(|trigger| trigger.chars().eq([c]))
    }
}
