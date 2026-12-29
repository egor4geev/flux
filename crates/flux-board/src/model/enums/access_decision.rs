/// Only native controls can resolve a prompt. Never deserialize this from page events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessDecision {
    Deny,
    Once,
    Always,
}
