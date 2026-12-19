use crate::git::model::log::view::LogScope;

impl LogScope {
    pub(in crate::git) fn path(&self) -> Option<&str> {
        match self {
            LogScope::All => None,
            LogScope::File { path } | LogScope::Lines { path, .. } => Some(path),
        }
    }
}
