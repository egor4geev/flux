use std::path::PathBuf;

/// The files whose merge tool the dialog opened: resolving one brings the dialog back.
#[derive(Default)]
pub(crate) struct FromDialog(pub(crate) std::collections::HashSet<PathBuf>);
