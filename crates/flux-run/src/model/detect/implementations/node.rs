use std::path::Path;

use super::target::{safe_name, target};
use crate::RunConfig;
use crate::RunLanguage::*;
use crate::model::manifests::{json, package_manager, script_kind, script_names};

pub(super) fn node(root: &Path, out: &mut Vec<RunConfig>) {
    let label = "package.json";
    let Some(package) = json(root, label) else {
        return;
    };
    let pm = package_manager(root, root);
    let priority = [
        "dev",
        "start",
        "serve",
        "preview",
        "test",
        "e2e",
        "build",
        "lint",
        "typecheck",
        "check",
        "format",
    ];
    let mut names: Vec<_> = script_names(&package)
        .into_iter()
        .filter(|name| safe_name(name))
        .collect();
    names.sort_by_key(|n| {
        (
            priority
                .iter()
                .position(|v| v == n)
                .unwrap_or(if n.starts_with("test:") {
                    5
                } else {
                    priority.len()
                }),
            *n,
        )
    });
    for name in names.into_iter().take(10) {
        out.push(target(
            JavaScript,
            label,
            &format!("{pm}: {name}"),
            script_kind(name),
            &format!("{pm} run {name}"),
        ));
    }
}
