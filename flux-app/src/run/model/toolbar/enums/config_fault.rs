/// Why a configuration can't be saved: each has its field in the form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ConfigFault {
    NoName,
    NoCommand,
    /// An open quote.
    BadCommand,
    BadPreLaunch,
    /// The variable in this row has a value and no name, or a name no process can have.
    BadVariable(usize),
    /// The variable in this row has the name of one above.
    SameVariable(usize),
}
