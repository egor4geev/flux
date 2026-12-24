use gpui::SharedString;

use crate::base::params::{Extra, Param};
use crate::frame::model::settings_view::Group;

/// A page as the search sees it.
pub(in crate::frame) struct Searched {
    pub(in crate::frame) group: Group,
    pub(in crate::frame) title: SharedString,
    /// What the page is about, in a sentence; may be empty.
    pub(in crate::frame) lead: SharedString,
    /// Where it is: "Agents › Claude Code".
    pub(in crate::frame) path: SharedString,
    pub(in crate::frame) params: Vec<Param>,
    pub(in crate::frame) extras: Vec<Extra>,
}
