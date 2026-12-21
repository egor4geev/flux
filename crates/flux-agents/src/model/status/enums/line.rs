/// A line of the tooltip.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Line {
    Command {
        label: String,
        time: Option<String>,
    },
    Agents {
        text: String,
        time: Option<String>,
    },
    Background(String),
    /// Working, nothing in particular runs (thinking, writing).
    Working {
        time: Option<String>,
    },
    Waiting(String),
    State(String),
}
