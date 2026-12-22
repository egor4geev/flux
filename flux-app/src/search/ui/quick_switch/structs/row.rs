use gpui::SharedString;

use crate::base::icons::{FileIcon, IconName};

/// A row of a level.
pub(in crate::search::ui::quick_switch) struct Row {
    pub(in crate::search::ui::quick_switch) label: SharedString,
    /// A quiet text on the right: the current choice of a level, the system's language.
    pub(in crate::search::ui::quick_switch) detail: Option<SharedString>,
    pub(in crate::search::ui::quick_switch) icon: Option<IconName>,
    /// A few icons of an icon set.
    pub(in crate::search::ui::quick_switch) samples: Vec<FileIcon>,
    /// The current choice.
    pub(in crate::search::ui::quick_switch) checked: bool,
}
