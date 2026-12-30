use std::path::Path;

use super::target::{safe_name, target};
use crate::RunConfig;
use crate::RunKind::*;
use crate::RunLanguage::*;
use crate::model::manifests::CargoPackage;

pub(super) fn cargo(root: &Path, out: &mut Vec<RunConfig>) {
    let label = "Cargo.toml";
    let Some(top) = CargoPackage::at(root) else {
        return;
    };
    let members = top.members();
    let workspace = top.workspace().is_some();
    let mut names = programs(&top);
    if !workspace && top.name().is_none() && names.is_empty() {
        return;
    }
    for name in members.iter().flat_map(programs) {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    for name in names.iter().filter(|name| safe_name(name)) {
        out.push(target(
            Rust,
            label,
            &format!("Cargo: {name}"),
            App,
            &format!("cargo run --bin {name}"),
        ));
    }
    let (name, command) = if workspace {
        ("Cargo: test workspace", "cargo test --workspace")
    } else {
        ("Cargo: test", "cargo test")
    };
    out.push(target(Rust, label, name, Test, command))
}

/// The programs of the package, the one `cargo run` takes first.
fn programs(package: &CargoPackage) -> Vec<String> {
    let mut names: Vec<String> = package
        .targets()
        .into_iter()
        .filter(|target| target.kind == "bin")
        .map(|target| target.name)
        .collect();
    names.sort_by(|a, b| {
        let usual = |name: &String| package.default_run() != Some(name.as_str());
        (usual(a), a).cmp(&(usual(b), b))
    });
    names
}
