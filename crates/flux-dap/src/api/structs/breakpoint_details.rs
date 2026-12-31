/// What makes a breakpoint more than a plain stop. Several at once go together: a message with a
/// condition is printed when it is true.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BreakpointDetails {
    /// It counts only when this expression of the program's language is true.
    pub condition: Option<String>,
    /// It counts only at these passes: `5`, `>= 10`, `% 3`.
    pub hits: Option<String>,
    /// It prints this and lets the program go on; an expression in `{}` is evaluated.
    pub message: Option<String>,
}
