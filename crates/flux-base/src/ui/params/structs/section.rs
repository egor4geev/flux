use gpui::{AnyElement, IntoElement, SharedString};

/// A part of a page under its heading.
#[derive(IntoElement)]
pub struct Section {
    pub(in crate::ui::params) heading: SharedString,
    pub(in crate::ui::params) side: Vec<AnyElement>,
    pub(in crate::ui::params) children: Vec<AnyElement>,
}
