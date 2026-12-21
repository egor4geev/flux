use crate::model::log::view::LogScope;

impl LogScope {
    pub(crate) fn path(&self) -> Option<&str> {
        match self {
            LogScope::All => None,
            LogScope::File { path } | LogScope::Lines { path, .. } => Some(path),
        }
    }
}
