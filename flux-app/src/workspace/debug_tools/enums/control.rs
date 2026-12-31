use crate::workspace::debug_tools::Standing;

/// Whether the agent may make the program go.
pub(in crate::workspace::debug_tools) enum Control {
    /// The debugging is the agent's, and the program is where it was when the call came.
    Yours(Standing),
    /// It is the agent's again, but the user has led the program elsewhere: what the agent wanted
    /// was about another place.
    Moved(Standing),
}
