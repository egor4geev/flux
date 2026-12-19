/// What the open picker fills.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::flows::ui) enum TargetPickerMode {
    /// The selected trigger's `settings.filter[field]`: several targets; the list stays open.
    Trigger,
    /// The selected action block's target argument: one target, or «From trigger» (the template
    /// it writes, when the flow's trigger offers one); picking closes the list.
    Action { from_trigger: Option<String> },
}
