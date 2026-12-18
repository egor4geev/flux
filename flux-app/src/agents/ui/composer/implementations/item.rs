use crate::agents::ui::composer::{Item, mention_path};

impl Item {
    /// What the token becomes.
    pub(in crate::agents::ui::composer) fn replacement(&self) -> String {
        match self {
            Item::File { path, .. } => format!("@{} ", mention_path(path)),
            Item::Command { name, .. } => format!("/{name} "),
        }
    }
}
