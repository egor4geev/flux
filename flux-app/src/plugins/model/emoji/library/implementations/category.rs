use crate::plugins::model::emoji::data;
use crate::plugins::model::emoji::library::{Category, Emoji};

impl Category {
    pub fn emoji(&self) -> &'static [Emoji] {
        &data::EMOJI[self.start..self.end]
    }
}
