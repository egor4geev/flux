#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::ui) enum PausePolicyChoice {
    QueueAndRun,
    WaitUntilStale,
    DropWhilePaused,
}
