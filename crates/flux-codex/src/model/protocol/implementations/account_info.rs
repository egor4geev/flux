use crate::model::protocol::{AccountInfo, format_plan_type};

impl AccountInfo {
    pub fn tier_label(&self) -> Option<String> {
        if let Some(plan) = self.plan_type.as_deref() {
            return format_plan_type(plan);
        }
        if self.account_type.as_deref() == Some("apiKey") {
            return Some("API Key".to_string());
        }
        None
    }
}
