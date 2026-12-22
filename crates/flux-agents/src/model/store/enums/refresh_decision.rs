/// Action to take when considering a subscription-limits refresh for an agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::model::store) enum RefreshDecision {
    Skip,
    FetchLive,
    FetchStandalone,
}
