use crate::model::completion::Source;

impl Source {
    pub fn triggers(&self, c: char) -> bool {
        self.triggers.iter().any(|trigger| trigger.chars().eq([c]))
    }
}
