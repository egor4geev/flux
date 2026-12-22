/// Whether the AI builder edits the currently open workflow or creates a brand-new one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AiBuilderMode {
    EditCurrent,
    CreateNew,
}
