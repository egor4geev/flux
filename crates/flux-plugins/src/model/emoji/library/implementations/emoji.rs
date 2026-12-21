use crate::i18n::{self, Lang};
use crate::model::emoji::library::Emoji;

impl Emoji {
    /// The name in the interface's language.
    pub fn local_name(&self) -> &'static str {
        match i18n::lang() {
            Lang::Ru if !self.name_ru.is_empty() => self.name_ru,
            _ => self.name,
        }
    }

    pub(in crate::model::emoji::library) fn words(
        &self,
    ) -> impl Iterator<Item = (usize, &'static str)> {
        self.words.split(' ').enumerate()
    }
}
