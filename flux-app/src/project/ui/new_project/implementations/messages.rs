//! What the form says: about the name, the identifier, the place, a failure of the disk.

use std::io::{self, ErrorKind};
use std::path::Path;

use flux_platform::paths::tilde;

use crate::i18n::{tr, trf};
use crate::project::model::new_project::{IdentifierKind, NameError, Preset};
use crate::project::services::new_project::Destination;

pub(in crate::project::ui::new_project) fn about_name(error: NameError) -> String {
    match error {
        NameError::Empty => tr("Enter the project’s name").into(),
        NameError::Dots | NameError::Separator => {
            tr("Enter one folder’s name, without a path").into()
        }
        NameError::Character(c) if c.is_control() => {
            tr("The name has a character that can’t be seen").into()
        }
        NameError::Character(c) => trf("A folder’s name can’t have “{0}” in it", &[&c]),
        NameError::Reserved => tr("Windows keeps this name for itself. Enter another one.").into(),
        NameError::Ending => tr("A folder’s name can’t end with a dot").into(),
        NameError::TooLong => tr("The name is too long").into(),
    }
}

pub(in crate::project::ui::new_project) fn about_identifier(kind: IdentifierKind) -> &'static str {
    match kind {
        IdentifierKind::Cargo => tr(
            "Latin letters, digits, “-” and “_”, a letter first. Rust’s own words can’t be used.",
        ),
        IdentifierKind::Plugin => tr(
            "Lowercase Latin letters, digits and “-”, a letter first. Rust’s own words can’t be used.",
        ),
        IdentifierKind::Npm => tr(
            "Lowercase Latin letters, digits, “-”, “_” and “.”. A dependency’s name can’t be used.",
        ),
        IdentifierKind::Go => tr(
            "The module’s path: Latin letters, digits, “-”, “_” and “.”, with “/” between names.",
        ),
    }
}

/// What is wrong with the project's name in its folder: the same name is taken.
pub(in crate::project::ui::new_project) fn about_taken(
    destination: Destination,
    parent: &Path,
    name: &str,
) -> Option<String> {
    let parent = tilde(parent);
    match destination {
        Destination::Occupied => Some(trf(
            "“{0}” already has a folder “{1}” with files in it. Enter another name.",
            &[&parent, &name],
        )),
        Destination::NotAFolder => Some(trf(
            "“{0}” already has a file “{1}”. Enter another name.",
            &[&parent, &name],
        )),
        _ => None,
    }
}

/// What is wrong with the folder the project goes into.
pub(in crate::project::ui::new_project) fn about_parent(
    destination: Destination,
    parent: &Path,
) -> Option<String> {
    let parent = tilde(parent);
    match destination {
        Destination::NoParent => Some(trf(
            "There is no folder “{0}” any more. Choose another one.",
            &[&parent],
        )),
        Destination::Denied => Some(trf(
            "No access to the folder “{0}”. Choose another one, or allow access in the system settings.",
            &[&parent],
        )),
        _ => None,
    }
}

/// Why the disk refused: a part of a sentence, after a colon.
pub(in crate::project::ui::new_project) fn about_disk(error: &io::Error) -> String {
    match error.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => tr("the disk is full").into(),
        ErrorKind::PermissionDenied => tr("no access").into(),
        ErrorKind::ReadOnlyFilesystem => tr("the disk is read-only").into(),
        ErrorKind::AlreadyExists => tr("something else has appeared there").into(),
        _ => error.to_string(),
    }
}

/// What to do in the new project, on one line: "npm install · npm run dev".
pub(in crate::project::ui::new_project) fn next_steps(preset: &Preset) -> Option<String> {
    if let Some(hint) = &preset.hint {
        return Some(tr(hint).to_string());
    }
    (!preset.steps().is_empty()).then(|| preset.steps().join(" · "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_place_blames_one_field_at_most() {
        let parent = Path::new("/projects");
        for (destination, name, folder) in [
            (Destination::Free, false, false),
            (Destination::Empty, false, false),
            (Destination::Occupied, true, false),
            (Destination::NotAFolder, true, false),
            (Destination::NoParent, false, true),
            (Destination::Denied, false, true),
        ] {
            assert_eq!(about_taken(destination, parent, "a").is_some(), name);
            assert_eq!(about_parent(destination, parent).is_some(), folder);
        }
    }
}
