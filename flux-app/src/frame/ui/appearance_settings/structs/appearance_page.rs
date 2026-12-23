use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{FocusHandle, Subscription};

use crate::base::components as ui;
use crate::frame::ui::appearance_settings::{FontList, Page};

/// The page shown in Settings.
pub struct AppearancePage {
    pub(in crate::frame::ui::appearance_settings) page: Page,
    pub(in crate::frame::ui::appearance_settings) focus_handle: FocusHandle,
    /// Where the choices of each control in a row were drawn, by its id: the pill of the selected
    /// one glides between them.
    pub(in crate::frame::ui::appearance_settings) segments:
        RefCell<HashMap<&'static str, Rc<ui::Segments>>>,
    /// The list of the code's fonts, while it is open.
    pub(in crate::frame::ui::appearance_settings) fonts: Option<FontList>,
    pub(in crate::frame::ui::appearance_settings) _subscriptions: Vec<Subscription>,
}
