#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::flows::ui) enum PausePolicyChoice {
    QueueAndRun,
    WaitUntilStale,
    DropWhilePaused,
}
