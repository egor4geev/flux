use std::rc::Rc;

use gpui::{FocusHandle, Subscription};

use crate::base::components as ui;
use crate::frame::ui::appearance_settings::Page;

/// The page shown in Settings.
pub struct AppearancePage {
    pub(in crate::frame::ui::appearance_settings) page: Page,
    pub(in crate::frame::ui::appearance_settings) focus_handle: FocusHandle,
    /// Where the scale's steps were drawn: the selected one's pill glides between them.
    pub(in crate::frame::ui::appearance_settings) scale_steps: Rc<ui::Segments>,
    pub(in crate::frame::ui::appearance_settings) _subscriptions: Vec<Subscription>,
}
