use flux_core::{ChangeSet, Rope};
use tree_sitter::InputEdit;

pub(in crate::model::syntax) enum PendingEdit {
    /// The computed tree edits (in ascending order of position).
    Ready(Vec<InputEdit>),
    /// There is no tree yet and the line count is unknown: `finish` will compute the edits from the
    /// line count in the job's result.
    Deferred { old_text: Rope, changes: ChangeSet },
}
