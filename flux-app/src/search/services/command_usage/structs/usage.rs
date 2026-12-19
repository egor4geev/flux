/// One command's usage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Usage {
    /// How many times the command was chosen, ever.
    pub count: u32,
    /// When it was chosen last: seconds since the Unix epoch.
    pub last_used: u64,
    /// The frecency as of `last_used`.
    pub rank: f64,
}
