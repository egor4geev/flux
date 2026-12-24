//! The presets of a new project, its name and identifier, and the list of the files it will have.
//!
//! The presets are data: `templates/projects/<id>/preset.toml` and the files beside it, built into
//! Flux ([`presets`]). [`plan`] fills a preset in with the project's name and gives the whole list of
//! the files: the form shows it, and the same list is written.

/// The enums, one per file.
mod enums {
    pub(super) mod badge;
    pub(super) mod badge_hue;
    pub(super) mod file_format;
    pub(super) mod identifier_kind;
    pub(super) mod name_error;
    pub(super) mod plan_error;
    pub(super) mod preset_group;
}
/// The structs, one per file.
mod structs {
    pub(super) mod preset;
    pub(super) mod project_file;
    pub(super) mod replacement;
}
/// Methods by type, free functions by purpose.
mod implementations {
    pub(super) mod catalog;
    pub(super) mod embedded;
    mod file_format;
    mod identifier_kind;
    pub(super) mod names;
    pub(super) mod planning;
    mod preset;
    mod preset_group;
}

pub(crate) use enums::badge::Badge;
pub(crate) use enums::badge_hue::BadgeHue;
pub(crate) use enums::identifier_kind::IdentifierKind;
pub(crate) use enums::name_error::NameError;
pub(crate) use enums::plan_error::PlanError;
pub(crate) use enums::preset_group::PresetGroup;
pub(crate) use implementations::catalog::presets;
pub(crate) use implementations::names::check_name;
pub(crate) use implementations::planning::plan;
pub(crate) use structs::preset::Preset;
pub(crate) use structs::project_file::ProjectFile;

use enums::file_format::FileFormat;
use implementations::embedded::EMBEDDED;
use structs::replacement::Replacement;
