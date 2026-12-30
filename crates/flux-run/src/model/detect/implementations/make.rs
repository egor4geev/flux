use std::path::Path;

use super::target::target;
use crate::RunConfig;
use crate::RunKind::*;
use crate::RunLanguage::*;
use crate::model::manifests::read;

pub(super) fn make(root: &Path, out: &mut Vec<RunConfig>) {
    let Some((label, text)) = ["GNUmakefile", "Makefile"]
        .into_iter()
        .find_map(|f| Some((f, read(root, f)?)))
    else {
        return;
    };
    let priority = [
        "run", "dev", "start", "build", "test", "check", "lint", "clean",
    ];
    let mut names: Vec<_> = text
        .lines()
        .filter_map(|line| {
            let (name, rest) = line.split_once(':')?;
            (!rest.starts_with('=')
                && name
                    .as_bytes()
                    .first()
                    .is_some_and(u8::is_ascii_alphanumeric)
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b)))
            .then_some(name)
        })
        .collect();
    names.sort_by_key(|n| {
        (
            priority
                .iter()
                .position(|v| v == n)
                .unwrap_or(priority.len()),
            *n,
        )
    });
    names.dedup();
    for name in names.into_iter().take(8) {
        let kind = match name {
            "run" | "dev" | "start" => App,
            "test" | "check" => Test,
            _ => Script,
        };
        out.push(target(
            Make,
            label,
            &format!("Make: {name}"),
            kind,
            &format!("make {name}"),
        ))
    }
}
