use crate::model::markdown::Needle;

impl Needle {
    pub fn new(query: &str, case_sensitive: bool) -> Self {
        let chars = match case_sensitive {
            true => query.chars().collect(),
            false => query.to_lowercase().chars().collect(),
        };
        Self {
            chars,
            case_sensitive,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }

    /// Whether the character `text` of a text is the character `wanted` of the query.
    pub(in crate::model::markdown) fn same(&self, text: char, wanted: char) -> bool {
        if text == wanted {
            return true;
        }
        if self.case_sensitive {
            return false;
        }
        // Most characters of most texts: no iterators of the Unicode tables for them.
        if text.is_ascii() && wanted.is_ascii() {
            return text.eq_ignore_ascii_case(&wanted);
        }
        text.to_lowercase().eq(wanted.to_lowercase())
    }
}
