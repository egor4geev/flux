use gpui::SharedString;

use crate::frame::ui::launchpad::{ChoiceRow, Choose};

impl ChoiceRow {
    pub fn new(label: impl Into<SharedString>, choose: Choose) -> Self {
        Self {
            label: label.into(),
            icon: None,
            checked: None,
            keys: None,
            stays: false,
            divided: false,
            choose,
            pinned: None,
        }
    }
}
