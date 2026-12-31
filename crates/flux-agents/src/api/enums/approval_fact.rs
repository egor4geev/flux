/// What a line under the command says on the card of a [`ToolApproval`].
///
/// [`ToolApproval`]: crate::api::ToolApproval
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ApprovalFact {
    /// Who runs the program: the debugger, with its command when it isn't one of Flux's own.
    Adapter,
    /// Where it runs, when that isn't the project's folder.
    Folder,
    /// What runs before it.
    Before,
    /// The names of the variables it gets, never their values.
    Variables,
    /// Which of the tests, when not all of them.
    Tests,
    /// The call the expression is evaluated in.
    Frame,
    /// The line of a breakpoint.
    Line,
    /// What has to stop to make room for it.
    Stops,
}
