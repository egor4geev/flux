use crate::api::GrantScope;

/// What "Allow in this session" remembers: a call with the same key isn't asked about again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApprovalGrant {
    /// Everything the user has approved with it: the tool, the command, its folder, its variables,
    /// the debugger. Whatever changes of these makes another key.
    pub key: String,
    pub scope: GrantScope,
}
