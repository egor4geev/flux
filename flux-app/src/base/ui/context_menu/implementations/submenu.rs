use gpui::{Action, SharedString};

use crate::base::icons::IconName;
use crate::base::ui::context_menu::{Item, Submenu, push_separator};

impl Submenu {
    pub fn entry(self, label: impl Into<SharedString>, action: impl Action) -> Self {
        self.entry_if(true, label, action)
    }

    /// An item that is visible but unavailable when `!enabled`.
    pub fn entry_if(
        self,
        enabled: bool,
        label: impl Into<SharedString>,
        action: impl Action,
    ) -> Self {
        self.boxed_entry_if(enabled, label, Box::new(action))
    }

    /// [`Self::entry_if`] with an action chosen at run time.
    pub fn boxed_entry_if(
        mut self,
        enabled: bool,
        label: impl Into<SharedString>,
        action: Box<dyn Action>,
    ) -> Self {
        self.items.push(Item::Entry {
            label: label.into(),
            action,
            enabled,
            checked: None,
            icon: None,
        });
        self
    }

    /// An entry with a leading icon and color.
    pub fn entry_with_icon(
        mut self,
        label: impl Into<SharedString>,
        glyph: IconName,
        color: gpui::Hsla,
        action: impl Action,
    ) -> Self {
        self.items.push(Item::Entry {
            label: label.into(),
            action: Box::new(action),
            enabled: true,
            checked: None,
            icon: Some((glyph, color)),
        });
        self
    }

    /// A separator; not drawn at the start, at the end, or twice in a row.
    pub fn separator(mut self) -> Self {
        push_separator(&mut self.items);
        self
    }
}
