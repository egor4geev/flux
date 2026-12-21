use std::collections::HashSet;

use gpui::{Entity, SharedString, Subscription};

use crate::GitStore;
use flux_base::input::TextInput;

/// The New Branch dialog, as JetBrains': the name (with the repository's prefixes a click away),
/// "Checkout branch", and "Overwrite existing branch" when the name is taken.
pub struct NewBranchDialog {
    pub(in crate::ui::branches::dialogs) git: Entity<GitStore>,
    pub(in crate::ui::branches::dialogs) repo: usize,
    pub(in crate::ui::branches::dialogs) start: String,
    pub(in crate::ui::branches::dialogs) input: Entity<TextInput>,
    pub(in crate::ui::branches::dialogs) checkout: bool,
    pub(in crate::ui::branches::dialogs) overwrite: bool,
    pub(in crate::ui::branches::dialogs) existing: HashSet<String>,
    pub(in crate::ui::branches::dialogs) current: Option<String>,
    /// The repository's name, when the window has several.
    pub(in crate::ui::branches::dialogs) repo_name: Option<String>,
    pub(in crate::ui::branches::dialogs) prefixes: Vec<String>,
    pub(in crate::ui::branches::dialogs) error: Option<SharedString>,
    /// The user typed: errors show from now on.
    pub(in crate::ui::branches::dialogs) edited: bool,
    pub(in crate::ui::branches::dialogs) _subscription: Subscription,
}
