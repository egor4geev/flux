//! Installed plugin rows, search, selection, permission summaries and labels for the manager.

/// The enums, one per file.
mod enums {
    pub(super) mod page;
    pub(super) mod place;
    pub(super) mod tab;
}
mod structs {
    pub(super) mod contribution_names;
    pub(super) mod permission_line;
    pub(super) mod shown;
}
mod implementations {
    pub(super) mod contributions;
    pub(super) mod groups;
    pub(super) mod installation;
    pub(super) mod log;
    mod page;
    pub(super) mod permissions;
    pub(super) mod place;
    mod plugin_report;
    mod shown;
    pub(super) mod status;
    mod tab;
}

pub use enums::page::Page;
pub(crate) use enums::place::Place;
pub(crate) use enums::tab::Tab;
pub(crate) use implementations::contributions::{
    debugger_label, icon_theme_names, install_label, language_label, theme_names,
};
use implementations::groups::is_on;
pub(crate) use implementations::groups::{
    GROUPS, dev_ids, group_label, listed, members, next_index, shown,
};
pub(crate) use implementations::installation::is_essential;
#[cfg(test)]
pub(crate) use implementations::installation::tests::{HELLO, candidate, lines};
pub(crate) use implementations::log::clock;
#[cfg(test)]
use implementations::permissions::permission_lines;
pub(crate) use implementations::permissions::{manifest_lines, translated};
pub use implementations::place::manager_params;
pub(crate) use implementations::place::{CHECK_UPDATES, MENU, extras, place_of};
pub(crate) use implementations::status::unavailable_reason;
pub(crate) use structs::contribution_names::ContributionNames;
use structs::permission_line::PermissionLine;
pub(crate) use structs::shown::Shown;
