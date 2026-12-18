use gpui::AnyElement;
use gpui::prelude::*;

use crate::base::motion;
use crate::editor::ui::lsp::status::Crossfade;

impl Crossfade {
    /// `element`, showing what `key` names: it fades in when that is new.
    pub(crate) fn apply<E>(&mut self, id: &'static str, key: u64, element: E) -> AnyElement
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
