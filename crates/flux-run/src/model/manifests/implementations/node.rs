use std::path::Path;

use super::files::{folders, json};
use crate::RunKind;

const LOCKS: &[(&str, &str)] = &[
    ("pnpm-lock.yaml", "pnpm"),
    ("yarn.lock", "yarn"),
    ("bun.lock", "bun"),
    ("bun.lockb", "bun"),
    ("package-lock.json", "npm"),
    ("npm-shrinkwrap.json", "npm"),
];

/// What installs the packages and runs the scripts of the `package.json` in `folder`: the one it
/// names, else the one whose lock file is there; else as in the folders above, up to `root`.
pub(in crate::model) fn package_manager(root: &Path, folder: &Path) -> &'static str {
    folders(root, &folder.join("package.json"))
        .find_map(|folder| {
            let package = json(folder, "package.json");
            let named = package
                .as_ref()
                .and_then(|package| package.get("packageManager")?.as_str())
                .and_then(|named| named.split('@').next());
            LOCKS
                .iter()
                .find(|(_, manager)| Some(*manager) == named)
                .or_else(|| LOCKS.iter().find(|(lock, _)| folder.join(lock).is_file()))
        })
        .map_or("npm", |(_, manager)| manager)
}

/// The scripts that can be asked for by name.
pub(in crate::model) fn script_names(package: &serde_json::Value) -> Vec<&str> {
    package
        .get("scripts")
        .and_then(|scripts| scripts.as_object())
        .into_iter()
        .flatten()
        .filter(|(name, command)| command.is_string() && !name.is_empty() && !name.starts_with('-'))
        .map(|(name, _)| name.as_str())
        .collect()
}

pub(in crate::model) fn script_kind(name: &str) -> RunKind {
    match name {
        "dev" | "start" | "serve" | "preview" => RunKind::App,
        "test" | "e2e" => RunKind::Test,
        name if name.starts_with("test:") => RunKind::Test,
        _ => RunKind::Script,
    }
}
