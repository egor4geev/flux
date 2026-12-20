use crate::base::model::markdown::Tag;

impl Tag {
    /// An attribute's value (`src`, `alt`, `width`).
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}
