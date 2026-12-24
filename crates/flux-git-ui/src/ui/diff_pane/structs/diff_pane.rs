use gpui::{Entity, FocusHandle, Subscription};

use crate::GitStore;
use crate::ui::diff_pane::DiffTarget;
use flux_editor::diff_view::DiffView;

pub(crate) struct DiffPane {
    pub(in crate::ui::diff_pane) git: Entity<GitStore>,
    /// Small diffs ([`DiffView::show_brief`]).
    pub(in crate::ui::diff_pane) brief: bool,
    pub(in crate::ui::diff_pane) target: Option<DiffTarget>,
    /// `None` with a target — its editor is awaited.
    pub(in crate::ui::diff_pane) view: Option<Entity<DiffView>>,
    pub(in crate::ui::diff_pane) events: Option<Subscription>,
    pub(in crate::ui::diff_pane) focus_handle: FocusHandle,
    pub(in crate::ui::diff_pane) _subscriptions: Vec<Subscription>,
}
