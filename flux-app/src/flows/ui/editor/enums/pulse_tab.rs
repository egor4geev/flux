#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::flows::ui) enum PulseTab {
    Approvals,
    Runs,
    Queue,
}
