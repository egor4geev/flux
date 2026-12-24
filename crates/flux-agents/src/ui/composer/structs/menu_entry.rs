use gpui::{Hsla, SharedString};

use crate::ui::composer::MenuPick;
use flux_base::icons::IconName;

/// A choice of a picker's menu.
pub(in crate::ui::composer) struct MenuEntry {
    pub(in crate::ui::composer) pick: MenuPick,
    pub(in crate::ui::composer) label: SharedString,
    pub(in crate::ui::composer) glyph: Option<(IconName, Hsla)>,
    /// A dim word after the label: "default".
    pub(in crate::ui::composer) note: Option<SharedString>,
    /// What it does, under the label.
    pub(in crate::ui::composer) detail: Option<SharedString>,
    pub(in crate::ui::composer) keys: Option<SharedString>,
    pub(in crate::ui::composer) checked: bool,
    pub(in crate::ui::composer) enabled: bool,
    pub(in crate::ui::composer) danger: bool,
}
