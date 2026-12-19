use gpui::{Entity, Subscription};

use crate::base::input::TextInput;
use crate::git::GitStore;
use crate::git::model::stash::DialogRepo;

/// The Stash Changes dialog, as in JetBrains IDEs: the repository (with several), the message,
/// "Include untracked files" and "Keep index"; or only the files selected in the commit window.
pub struct StashDialog {
    pub(in crate::git::ui::stash) git: Entity<GitStore>,
    pub(in crate::git::ui::stash) repos: Vec<DialogRepo>,
    /// Index into `repos`.
    pub(in crate::git::ui::stash) chosen: usize,
    /// Only these paths (relative); empty — every change.
    pub(in crate::git::ui::stash) paths: Vec<String>,
    pub(in crate::git::ui::stash) message: Entity<TextInput>,
    pub(in crate::git::ui::stash) include_untracked: bool,
    pub(in crate::git::ui::stash) keep_index: bool,
    pub(in crate::git::ui::stash) _subscription: Subscription,
}
