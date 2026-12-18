use crate::i18n::Lang;
use crate::welcome::ui::whats_new::Text;

impl Text {
    /// The text in the interface language (English when there is no translation).
    pub fn get(&self, lang: Lang) -> &str {
        match lang {
            Lang::Ru => self.ru.as_deref().unwrap_or(&self.en),
            Lang::En => &self.en,
        }
    }
}
