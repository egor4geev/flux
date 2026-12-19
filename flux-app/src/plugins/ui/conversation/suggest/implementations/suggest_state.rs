use crate::plugins::ui::conversation::suggest::Suggest;

impl Suggest {
    /// The list shows: a word asks and the plugin has items for it.
    pub fn is_open(&self) -> bool {
        self.token.is_some() && !self.items.is_empty()
    }

    pub(in crate::plugins::ui::conversation::suggest) fn selected_index(&self) -> usize {
        self.selected
            .as_ref()
            .and_then(|key| self.items.iter().position(|item| item.key == *key))
            .unwrap_or(0)
    }
}
