use flux_run::RunConfig;
use gpui::{Entity, FocusHandle, ScrollHandle, Subscription};

use crate::base::input::TextInput;

/// Anchored popover for filtering, selecting, quick-running, and editing run configurations.
pub(crate) struct RunPopover {
    pub(in crate::run::ui::toolbar) configs: Vec<RunConfig>,
    pub(in crate::run::ui::toolbar) active_id: Option<String>,
    pub(in crate::run::ui::toolbar) query: Entity<TextInput>,
    pub(in crate::run::ui::toolbar) selected: usize,
    pub(in crate::run::ui::toolbar) list_scroll: ScrollHandle,
    pub(in crate::run::ui::toolbar) focus_handle: FocusHandle,
    pub(in crate::run::ui::toolbar) _subscriptions: Vec<Subscription>,
}
