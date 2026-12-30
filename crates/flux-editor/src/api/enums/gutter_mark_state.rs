/// How what a mark of the gutter stands at did last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GutterMarkState {
    /// Nothing is known.
    #[default]
    Plain,
    Running,
    Passed,
    Failed,
}
