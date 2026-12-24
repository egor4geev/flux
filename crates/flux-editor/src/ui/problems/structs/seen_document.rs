use std::path::Path;
use std::sync::Arc;

/// An open document as the panel last read it: most of its changes (the caret, the scroll) leave
/// its problems as they were.
pub(in crate::ui::problems) struct SeenDocument {
    pub(in crate::ui::problems) path: Option<Arc<Path>>,
    /// [`Diagnostics::revision`](crate::diagnostics::Diagnostics::revision).
    pub(in crate::ui::problems) revision: u64,
}
