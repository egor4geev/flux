/// A reserved draft cannot start or accept a direct send before consent and isolation are ready.
#[derive(Default)]
pub(in crate::model::session) enum SubagentLaunch {
    #[default]
    Ready,
    AwaitingApproval,
    Preparing,
    Closed(String),
    Finished,
}
