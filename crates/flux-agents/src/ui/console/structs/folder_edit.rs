use gpui::{Entity, Subscription};

use crate::ui::console::FolderEditKind;
use flux_base::input::TextInput;

/// Active inline `TextInput` for creating or renaming a folder in the console.
pub(in crate::ui::console) struct FolderEdit {
    pub(in crate::ui::console) kind: FolderEditKind,
    pub(in crate::ui::console) input: Entity<TextInput>,
    pub(in crate::ui::console) _focus_sub: Subscription,
}
