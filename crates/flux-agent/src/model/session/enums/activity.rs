/// Current live activity shown in the status line and console badge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Activity {
    Requesting,
    Thinking {
        tokens: u64,
    },
    Responding,
    /// Running a tool: display label (e.g. `"Bash"`, `"Edit"`, `"Reading main.rs"`).
    Tool(String),
    Compacting,
    Retrying {
        attempt: u32,
        max: u32,
    },
}
