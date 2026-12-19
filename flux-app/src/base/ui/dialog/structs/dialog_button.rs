use gpui::SharedString;

use crate::base::api::ButtonRole;

#[derive(Debug, Clone)]
pub struct DialogButton {
    pub label: SharedString,
    pub role: ButtonRole,
}
