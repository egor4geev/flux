use std::path::PathBuf;

/// The files whose merge tool the dialog opened: resolving one brings the dialog back.
#[derive(Default)]
pub(in crate::git) struct FromDialog(pub(in crate::git) std::collections::HashSet<PathBuf>);
