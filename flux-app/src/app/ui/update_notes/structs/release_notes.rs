use flux_update::Manifest;
use gpui::{FocusHandle, Subscription};

use crate::base::markdown::Block;

pub struct ReleaseNotes {
    pub(in crate::app::ui::update_notes) focus_handle: FocusHandle,
    pub(in crate::app::ui::update_notes) manifest: Manifest,
    pub(in crate::app::ui::update_notes) blocks: Vec<Block>,
    pub(in crate::app::ui::update_notes) _subscription: Option<Subscription>,
}
