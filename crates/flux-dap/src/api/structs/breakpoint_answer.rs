/// What the adapter made of a breakpoint.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BreakpointAnswer {
    /// The program can stop there. Not yet, before the module with the code is loaded.
    pub verified: bool,
    /// The line it stands at really, from 0, when it isn't the one asked for.
    pub line: Option<usize>,
    /// Why not, in the adapter's words.
    pub message: Option<String>,
}
