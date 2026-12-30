use std::path::Path;

use crate::api::FileTargets;
use crate::model::manifests::{MAKEFILES, relative};
use crate::model::targets::implementations::{
    cpp, go, javascript, makefile, package_json, python, rust,
};

/// Whether the file, by its name, is of a kind [`detect_targets`] looks through: the text of the
/// others needn't be read.
pub fn may_have_targets(path: &Path) -> bool {
    let name = path.file_name().and_then(|name| name.to_str());
    name.is_some_and(|name| {
        name == "package.json"
            || MAKEFILES.contains(&name)
            || name.rsplit_once('.').is_some_and(|(_, extension)| {
                matches!(extension, "rs" | "py" | "go")
                    || javascript::EXTENSIONS.contains(&extension)
                    || cpp::EXTENSIONS.contains(&extension)
            })
    })
}

/// What can be run in the file `path` of the project `root`, whose text (maybe not saved yet) is
/// `text`. Reads the manifests around it: not for the UI thread.
pub fn detect_targets(root: &Path, path: &Path, text: &str) -> FileTargets {
    let Some(file) = relative(root, path) else {
        return FileTargets::default();
    };
    let name = file.rsplit('/').next().unwrap_or(&file);
    let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
    let found = match extension {
        _ if name == "package.json" => package_json::targets(root, path, &file, text),
        _ if MAKEFILES.contains(&name) => makefile::targets(root, path, &file, text),
        "rs" => rust::targets(root, path, &file, text),
        "py" => python::targets(root, path, &file, text),
        "go" => go::targets(root, path, &file, text),
        _ if javascript::EXTENSIONS.contains(&extension) => {
            javascript::targets(root, path, &file, text)
        }
        _ if cpp::EXTENSIONS.contains(&extension) => cpp::targets(root, path, &file, text),
        _ => None,
    };
    found.unwrap_or_default()
}
