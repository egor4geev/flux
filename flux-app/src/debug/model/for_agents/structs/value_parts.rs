use flux_dap::VariablesRef;

/// The parts of a value that the debugger is asked for: all of them, or a page of a long list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ValueParts {
    pub(crate) of: VariablesRef,
    /// How many go by their number.
    pub(crate) indexed: Option<usize>,
    /// The first one of the page.
    pub(crate) from: usize,
    /// The name of the value, whole: `user.address`. Empty — the variables of a scope.
    pub(crate) name: String,
    /// How many levels to open, this one included.
    pub(crate) levels: usize,
}
