use gpui::{AnyElement, SharedString};

/// One line of what the agent did.
pub(crate) struct Step {
    /// 14 px: what kind of step it is, or that it runs.
    pub(crate) icon: AnyElement,
    /// What it did: "Read 2 files", "Ran".
    pub(crate) title: SharedString,
    /// With what: a command, a query.
    pub(crate) detail: Option<AnyElement>,
    /// How it went, on the right: "exit code 0", "9 matches".
    pub(crate) meta: Option<AnyElement>,
    /// Whether its body is open; `None` — there is nothing to open.
    pub(crate) open: Option<bool>,
}
