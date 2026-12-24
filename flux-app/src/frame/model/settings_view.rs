//! Settings pages and their groups, sidebar positions, language labels and server operations.

mod enums {
    pub(super) mod group;
    pub(super) mod operation;
    pub(super) mod section;
}
mod implementations {
    mod group;
    pub(super) mod languages;
    pub(super) mod sidebar;
}

pub(in crate::frame) use enums::group::Group;
pub(in crate::frame) use enums::operation::Operation;
pub(crate) use enums::section::Section;
pub(in crate::frame) use implementations::languages::languages;
#[cfg(feature = "scenario")]
pub(in crate::frame) use implementations::sidebar::parse_section;
pub(in crate::frame) use implementations::sidebar::sidebar_row;
