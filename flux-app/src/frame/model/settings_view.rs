//! Settings pages and their groups, the sidebar's rows, the search, language labels and server operations.

mod enums {
    pub(super) mod group;
    pub(super) mod hit;
    pub(super) mod nav_row;
    pub(super) mod operation;
    pub(super) mod section;
}
mod structs {
    pub(super) mod finding;
    pub(super) mod searched;
}
mod implementations {
    pub(super) mod finding;
    mod group;
    pub(super) mod languages;
    pub(super) mod sidebar;
}

pub(in crate::frame) use enums::group::Group;
pub(in crate::frame) use enums::hit::Hit;
pub(in crate::frame) use enums::nav_row::NavRow;
pub(in crate::frame) use enums::operation::Operation;
pub(crate) use enums::section::Section;
pub(in crate::frame) use implementations::finding::{fault, find};
pub(in crate::frame) use implementations::languages::languages;
#[cfg(feature = "scenario")]
pub(in crate::frame) use implementations::sidebar::parse_section;
pub(in crate::frame) use implementations::sidebar::{nav_rows, next_page};
pub(in crate::frame) use structs::finding::Finding;
pub(in crate::frame) use structs::searched::Searched;
