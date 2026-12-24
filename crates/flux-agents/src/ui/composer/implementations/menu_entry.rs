use gpui::{Hsla, SharedString};

use crate::ui::composer::{MenuEntry, MenuPick};
use flux_base::icons::IconName;

impl MenuEntry {
    pub(in crate::ui::composer) fn new(pick: MenuPick, label: impl Into<SharedString>) -> Self {
        Self {
            pick,
            label: label.into(),
            glyph: None,
            note: None,
            detail: None,
            keys: None,
            checked: false,
            enabled: true,
            danger: false,
        }
    }

    pub(in crate::ui::composer) fn glyph(mut self, name: IconName, color: Hsla) -> Self {
        self.glyph = Some((name, color));
        self
    }

    pub(in crate::ui::composer) fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into()).filter(|detail| !detail.is_empty());
        self
    }

    pub(in crate::ui::composer) fn note(mut self, note: Option<&'static str>) -> Self {
        self.note = note.map(Into::into);
        self
    }

    pub(in crate::ui::composer) fn keys(mut self, keys: Option<SharedString>) -> Self {
        self.keys = keys;
        self
    }

    pub(in crate::ui::composer) fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub(in crate::ui::composer) fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub(in crate::ui::composer) fn danger(mut self, danger: bool) -> Self {
        self.danger = danger;
        self
    }
}
