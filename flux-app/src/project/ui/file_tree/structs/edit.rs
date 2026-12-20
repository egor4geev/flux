use gpui::{Entity, SharedString, Subscription};

use crate::base::input::TextInput;
use crate::project::model::file_tree::EditTarget;

/// In-place name editing: a new file or directory, or a rename.
pub(in crate::project::ui::file_tree) struct Edit {
    pub(in crate::project::ui::file_tree) target: EditTarget,
    pub(in crate::project::ui::file_tree) input: Entity<TextInput>,
    /// Why the operation failed (invalid name, name already exists): shown in red under the field,
    /// and the field stays.
    pub(in crate::project::ui::file_tree) error: Option<SharedString>,
    /// An operation is already in progress, so a repeated ↵ does nothing.
    pub(in crate::project::ui::file_tree) pending: bool,
    pub(in crate::project::ui::file_tree) _subscriptions: [Subscription; 2],
}
