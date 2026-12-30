use std::path::Path;

use super::target::{safe_name, target};
use crate::RunConfig;
use crate::RunKind::*;
use crate::RunLanguage::*;
use crate::model::manifests::read;

pub(super) fn node(root: &Path, out: &mut Vec<RunConfig>) {
    let label = "package.json";
    let Some(doc) =
        read(root, label).and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
    else {
        return;
    };
    let Some(scripts) = doc.get("scripts").and_then(|s| s.as_object()) else {
        return;
    };
    let pm = [
        ("pnpm-lock.yaml", "pnpm"),
        ("yarn.lock", "yarn"),
        ("bun.lock", "bun"),
        ("bun.lockb", "bun"),
    ]
    .into_iter()
    .find(|(file, _)| root.join(file).is_file())
    .map_or("npm", |(_, pm)| pm);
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
    let mut names: Vec<_> = scripts
        .iter()
        .filter(|(k, v)| safe_name(k) && v.is_string())
        .map(|(k, _)| k.as_str())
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
        let kind = match name {
            "dev" | "start" | "serve" | "preview" => App,
            "test" | "e2e" => Test,
            n if n.starts_with("test:") => Test,
            _ => Script,
        };
        out.push(target(
            JavaScript,
            label,
            &format!("{pm}: {name}"),
            kind,
            &format!("{pm} run {name}"),
        ));
    }
}
