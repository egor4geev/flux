use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use super::target::{safe_name, target};
use crate::RunConfig;
use crate::RunKind::*;
use crate::RunLanguage::*;
use crate::model::manifests::{dirs, manifest};

fn bins(root: &Path, doc: &toml::Table) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    if let Some(list) = doc.get("bin").and_then(|v| v.as_array()) {
        names.extend(
            list.iter()
                .filter_map(|b| b.get("name")?.as_str().map(String::from)),
        );
    }
    if let Some(pkg) = doc.get("package")
        && let Some(name) = pkg.get("name").and_then(|v| v.as_str())
        && pkg.get("autobins").and_then(|v| v.as_bool()) != Some(false)
        && root.join("src/main.rs").is_file()
    {
        names.insert(name.into());
    }
    names
}

fn member_dirs(root: &Path, member: &str) -> Vec<PathBuf> {
    let mut path = root.to_path_buf();
    for component in Path::new(member).components() {
        match component {
            Component::CurDir => continue,
            Component::Normal(name) => {
                path.push(name);
                if path.is_symlink() {
                    return vec![];
                }
            }
            _ => return vec![],
        }
    }
    let Some((parent, pattern)) = path.parent().zip(path.file_name().and_then(|n| n.to_str()))
    else {
        return vec![];
    };
    if path == root || !pattern.contains(['*', '?', '[']) {
        return vec![path];
    }
    dirs(parent)
        .into_iter()
        .filter(|dir| {
            dir.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| flux_platform::glob::glob_matches(pattern, n))
        })
        .collect()
}

pub(super) fn cargo(root: &Path, out: &mut Vec<RunConfig>) {
    let label = "Cargo.toml";
    let Some(doc) = manifest(root, label) else {
        return;
    };
    let workspace = doc.get("workspace").and_then(|v| v.as_table());
    if workspace.is_none() && !doc.contains_key("package") && !doc.contains_key("bin") {
        return;
    }
    let mut names = bins(root, &doc);
    if let Some(members) = workspace.and_then(|w| w.get("members")?.as_array()) {
        for member in members.iter().filter_map(|m| m.as_str()) {
            for dir in member_dirs(root, member) {
                if let Some(pkg) = manifest(&dir, label) {
                    names.extend(bins(&dir, &pkg))
                }
            }
        }
    }
    for name in names
        .into_iter()
        .filter(|n| safe_name(n))
        .take(if workspace.is_some() { 6 } else { usize::MAX })
    {
        out.push(target(
            Rust,
            label,
            &format!("Cargo: {name}"),
            App,
            &format!("cargo run --bin {name}"),
        ));
    }
    let (name, cmd) = if workspace.is_some() {
        ("Cargo: test workspace", "cargo test --workspace")
    } else {
        ("Cargo: test", "cargo test")
    };
    out.push(target(Rust, label, name, Test, cmd))
}
