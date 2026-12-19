//! Installed plugin rows, search, selection, permission summaries and labels for the manager.

/// The enums, one per file.
mod enums {
    pub(super) mod page;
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
    mod shown;
    pub(super) mod status;
    mod tab;
}

pub use enums::page::Page;
pub(in crate::plugins) use enums::tab::Tab;
pub(in crate::plugins) use implementations::contributions::{
    icon_theme_names, install_label, language_label, theme_names,
};
use implementations::groups::is_on;
pub(in crate::plugins) use implementations::groups::{
    GROUPS, dev_ids, group_label, listed, members, next_index, shown,
};
pub(in crate::plugins) use implementations::installation::is_essential;
#[cfg(test)]
pub(in crate::plugins) use implementations::installation::tests::{HELLO, candidate, lines};
pub(in crate::plugins) use implementations::log::clock;
#[cfg(test)]
use implementations::permissions::permission_lines;
pub(in crate::plugins) use implementations::permissions::{manifest_lines, translated};
pub(in crate::plugins) use implementations::status::unavailable_reason;
pub(crate) use structs::contribution_names::ContributionNames;
use structs::permission_line::PermissionLine;
pub(in crate::plugins) use structs::shown::Shown;
