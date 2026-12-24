use gpui::{Action, SharedString};

use crate::icons::IconName;

pub(in crate::ui::context_menu) enum Item {
    Entry {
        label: SharedString,
        action: Box<dyn Action>,
        enabled: bool,
        /// A switch's state, shown with a check mark (the editor's Soft-Wrap); `None` — not a
        /// switch.
        checked: Option<bool>,
        /// The icon before the label; without a color of its own (an agent's sign) it is muted.
        icon: Option<(IconName, Option<gpui::Hsla>)>,
        /// It takes something away for good: red.
        danger: bool,
    },
    Separator,
    Submenu {
        label: SharedString,
        items: Vec<Item>,
        icon: Option<(IconName, Option<gpui::Hsla>)>,
    },
}
