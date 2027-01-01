/// What "Allow in this session" covers, for the words on the card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GrantScope {
    /// This command, unchanged.
    Command,
    /// Any tests with this runner: "cargo test".
    Runner(String),
    /// Any expression while this debugging lasts.
    Debugging,
}
