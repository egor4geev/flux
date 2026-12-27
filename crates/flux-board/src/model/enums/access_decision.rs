/// Only native controls can resolve a prompt. Never deserialize this from page events.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AccessDecision {
    Deny,
    Once,
    ForBoard,
}
