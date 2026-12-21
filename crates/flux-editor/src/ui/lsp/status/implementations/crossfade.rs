use gpui::AnyElement;
use gpui::prelude::*;

use crate::ui::lsp::status::Crossfade;
use flux_base::motion;

impl Crossfade {
    /// `element`, showing what `key` names: it fades in when that is new.
    pub fn apply<E>(&mut self, id: &'static str, key: u64, element: E) -> AnyElement
    where
        E: Styled + IntoElement + 'static,
    {
        if self.shown.is_some_and(|shown| shown != key) {
            self.changes += 1;
        }
        self.shown = Some(key);
        if self.changes == 0 {
            return element.into_any_element();
        }
        motion::Appear::fade().apply((id, self.changes), element)
    }
}
