/// A waiting tool/edit permission request answered inline in the console.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::agents::ui::console) struct QuickPermission {
    pub(in crate::agents::ui::console) request: String,
    pub(in crate::agents::ui::console) detail: String,
    pub(in crate::agents::ui::console) always_label: Option<String>,
    pub(in crate::agents::ui::console) always_option_id: Option<String>,
    pub(in crate::agents::ui::console) allow_suggestions: Vec<serde_json::Value>,
}
