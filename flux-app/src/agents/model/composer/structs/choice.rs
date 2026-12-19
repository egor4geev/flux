/// A choice made here (a model, effort, a mode), shown until the CLI reports the session's value
/// anew: the confirmation comes with the next status or turn, an unsupported choice is never
/// confirmed and the CLI's value wins as soon as it changes.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::agents) struct Choice<T> {
    pub(in crate::agents) value: T,
    /// What the session reported when the choice was made.
    pub(in crate::agents) reported: T,
}
