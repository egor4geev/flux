/// A waiting tool/edit permission request answered inline in the console.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::ui::console) struct QuickPermission {
    pub(in crate::ui::console) request: String,
    pub(in crate::ui::console) detail: String,
    pub(in crate::ui::console) always_label: Option<String>,
    pub(in crate::ui::console) always_option_id: Option<String>,
    /// What "Always" covers, when it says more than its label.
    pub(in crate::ui::console) always_about: Option<String>,
    /// About running or debugging: allowed only with everything about it in sight.
    pub(in crate::ui::console) runs: bool,
    /// What else runs, where and with what: "Runs before it" and its command first, each with the
    /// lines it may take.
    pub(in crate::ui::console) facts: Vec<(&'static str, String, usize)>,
    /// What has to stop for it.
    pub(in crate::ui::console) stops: Option<String>,
    /// Everything of it is in sight in the row, as last measured.
    pub(in crate::ui::console) whole: bool,
    pub(in crate::ui::console) allow_suggestions: Vec<serde_json::Value>,
}
