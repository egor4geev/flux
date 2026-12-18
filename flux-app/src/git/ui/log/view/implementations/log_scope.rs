use crate::git::ui::log::view::LogScope;

impl LogScope {
    pub(in crate::git::ui::log::view) fn path(&self) -> Option<&str> {
        match self {
            LogScope::All => None,
            LogScope::File { path } | LogScope::Lines { path, .. } => Some(path),
        }
    }
}
