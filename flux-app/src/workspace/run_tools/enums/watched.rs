/// Whose changes a call waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Watched {
    /// The run panel: how its runs are doing.
    Runs,
    /// The run with this serial number: what it prints, too.
    Output(u64),
    Debugger,
}
