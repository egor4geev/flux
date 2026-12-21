use gpui::{Entity, Subscription};

use crate::GitStore;
use crate::model::stash::DialogRepo;
use flux_base::input::TextInput;

/// The Stash Changes dialog, as in JetBrains IDEs: the repository (with several), the message,
/// "Include untracked files" and "Keep index"; or only the files selected in the commit window.
pub struct StashDialog {
    pub(in crate::ui::stash) git: Entity<GitStore>,
    pub(in crate::ui::stash) repos: Vec<DialogRepo>,
    /// Index into `repos`.
    pub(in crate::ui::stash) chosen: usize,
    /// Only these paths (relative); empty — every change.
    pub(in crate::ui::stash) paths: Vec<String>,
    pub(in crate::ui::stash) message: Entity<TextInput>,
    pub(in crate::ui::stash) include_untracked: bool,
    pub(in crate::ui::stash) keep_index: bool,
    pub(in crate::ui::stash) _subscription: Subscription,
}
