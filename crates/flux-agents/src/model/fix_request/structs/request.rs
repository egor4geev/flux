//! A request for the agent and the title of its session.

/// A request for Claude and the title of its session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub title: String,
    pub text: String,
}
