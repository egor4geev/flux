use gpui::{Entity, ScrollHandle, Subscription};

use crate::base::input::TextInput;

/// "Keyboard Shortcuts" over a project's window: the keys by section, with a search.
pub struct KeysWindow {
    pub(in crate::welcome::ui::shortcuts) query: Entity<TextInput>,
    pub(in crate::welcome::ui::shortcuts) scroll: ScrollHandle,
    pub(in crate::welcome::ui::shortcuts) _query_changed: Subscription,
}
