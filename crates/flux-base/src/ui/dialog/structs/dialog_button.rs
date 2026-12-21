use gpui::SharedString;

use crate::api::ButtonRole;

#[derive(Debug, Clone)]
pub struct DialogButton {
    pub label: SharedString,
    pub role: ButtonRole,
}
