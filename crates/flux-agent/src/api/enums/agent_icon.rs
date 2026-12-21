/// Visual icon kind for an agent (mapped to SVG masks and brand styles in the UI).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AgentIcon {
    Claude,
    Gemini,
    ChatGpt,
    /// A custom or future agent icon identified by name.
    Custom(String),
}
