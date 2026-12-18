use gpui::{Action, SharedString};

use crate::base::icons::IconName;

pub(in crate::base::ui::context_menu) enum Item {
    Entry {
        label: SharedString,
        action: Box<dyn Action>,
        enabled: bool,
        /// A switch's state, shown with a check mark (the editor's Soft-Wrap); `None` — not a
        /// switch.
        checked: Option<bool>,
        /// Optional leading icon with color (e.g. agent glyphs in menus).
        icon: Option<(IconName, gpui::Hsla)>,
    },
    Separator,
    Submenu {
        label: SharedString,
        items: Vec<Item>,
        icon: Option<(IconName, gpui::Hsla)>,
    },
}
