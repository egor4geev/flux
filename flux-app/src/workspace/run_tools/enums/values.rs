/// Which values of the variables a program gets are told besides the names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace::run_tools) enum Values {
    /// Those that decide what program runs: for the user, who is asked about it.
    Deciding,
    /// None at all: for the agent.
    None,
}
