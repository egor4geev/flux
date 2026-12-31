/// Who asks for a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvaluateContext {
    /// The console: the expression may do something.
    Console,
    /// A watch: again at every stop, nothing may change.
    Watch,
    /// The pointer over the code.
    Hover,
}
