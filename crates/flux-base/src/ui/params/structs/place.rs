use gpui::{IntoElement, SharedString};

use crate::ui::params::Corners;

/// A place of a page a link may lead to: fills its parent, which is `relative()`.
#[derive(IntoElement)]
pub struct Place {
    pub(in crate::ui::params) id: SharedString,
    pub(in crate::ui::params) corners: Corners,
}
