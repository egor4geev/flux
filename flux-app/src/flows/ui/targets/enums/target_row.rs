use flux_plugin::automation::AutomationTarget;

/// A row of the picker's list.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::flows::ui) enum TargetRow {
    /// «From trigger»: the template to write.
    FromTrigger(String),
    Target(AutomationTarget),
}
