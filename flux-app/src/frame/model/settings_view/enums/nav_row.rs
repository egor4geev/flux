use crate::frame::model::settings_view::Group;

/// A row of the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::frame) enum NavRow {
    /// The name of a group; folded, its pages are hidden.
    Group { group: Group, folded: bool },
    /// A page by its place among all of them.
    Page(usize),
}
