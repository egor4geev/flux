/// The brackets of a secret's value that are open at some place of the output.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::model::test_run) struct OpenBrackets {
    pub(in crate::model::test_run) depth: usize,
    /// They belong to a `token`, maybe a lexer's: only what looks like a key is hidden in them.
    pub(in crate::model::test_run) soft: bool,
}
