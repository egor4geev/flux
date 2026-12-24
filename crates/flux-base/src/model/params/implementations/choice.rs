use gpui::SharedString;
use serde_json::Value;

use crate::icons::IconName;
use crate::model::params::Choice;

impl Choice {
    pub fn new(value: impl Into<Value>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            detail: SharedString::default(),
            icon: None,
        }
    }

    /// What it means, in a sentence.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = detail.into();
        self
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }
}
