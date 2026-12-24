use gpui::{AnyElement, IntoElement, SharedString};

use crate::ui::params::Corners;

/// A row of a card without a parameter behind it: a fact, a state, a button.
#[derive(IntoElement)]
pub struct Line {
    pub(in crate::ui::params) label: SharedString,
    /// The name stands out: a thing of its own (a server), not a fact.
    pub(in crate::ui::params) strong: bool,
    pub(in crate::ui::params) hint: Option<AnyElement>,
    pub(in crate::ui::params) before: Option<AnyElement>,
    pub(in crate::ui::params) beside: Option<AnyElement>,
    pub(in crate::ui::params) control: Option<AnyElement>,
    pub(in crate::ui::params) place: Option<SharedString>,
    pub(in crate::ui::params) corners: Corners,
}
