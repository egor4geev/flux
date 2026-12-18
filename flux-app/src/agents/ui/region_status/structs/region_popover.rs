use gpui::{FocusHandle, Subscription, Task};

// --- The popover ---

pub struct RegionPopover {
    pub(in crate::agents::ui::region_status) focus_handle: FocusHandle,
    pub(in crate::agents::ui::region_status) _subscription: Option<Subscription>,
    pub(in crate::agents::ui::region_status) _tick: Task<()>,
}
