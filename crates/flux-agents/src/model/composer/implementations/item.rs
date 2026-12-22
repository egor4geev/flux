use crate::model::composer::{Item, mention_path};

impl Item {
    /// What the token becomes.
    pub(crate) fn replacement(&self) -> String {
        match self {
            Item::File { path, .. } => format!("@{} ", mention_path(path)),
            Item::Command { name, .. } => format!("/{name} "),
        }
    }
}
