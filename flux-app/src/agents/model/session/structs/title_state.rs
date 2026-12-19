/// Flux-side title ownership for a session.
///
/// Agents with `Capabilities::rename_session == false` (such as Gemini over ACP) cannot persist
/// custom session titles in their own storage, so Flux keeps `custom` locally and saves it to
/// `agent-titles.json` once a session id exists. Agents with native `rename_session` (Claude Code)
/// queue `pending_native` when renamed while disconnected (e.g. a draft before its first message)
/// and flush it once the backend reports `Ready`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(in crate::agents::model::session) struct TitleState {
    pub(in crate::agents::model::session) custom: Option<String>,
    pub(in crate::agents::model::session) pending_native: Option<String>,
}
