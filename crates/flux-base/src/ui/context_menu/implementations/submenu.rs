use gpui::{Action, SharedString};

use crate::icons::IconName;
use crate::ui::context_menu::{Item, Submenu, push_separator, set_danger, set_icon};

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
            danger: false,
        });
        self
    }

    /// The icon of the entry added last.
    pub fn icon(mut self, name: IconName) -> Self {
        set_icon(&mut self.items, name);
        self
    }

    /// The entry added last takes something away for good: it is red.
    pub fn danger(mut self) -> Self {
        set_danger(&mut self.items);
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
            icon: Some((glyph, Some(color))),
            danger: false,
        });
        self
    }

    /// A switch inside a submenu: the label with a check mark while `checked`.
    pub fn check_entry(
        mut self,
        label: impl Into<SharedString>,
        checked: bool,
        action: impl Action,
    ) -> Self {
        self.items.push(Item::Entry {
            label: label.into(),
            action: Box::new(action),
            enabled: true,
            checked: Some(checked),
            icon: None,
            danger: false,
        });
        self
    }

    /// A separator; not drawn at the start, at the end, or twice in a row.
    pub fn separator(mut self) -> Self {
        push_separator(&mut self.items);
        self
    }
}
