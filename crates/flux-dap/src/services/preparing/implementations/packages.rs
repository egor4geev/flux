//! The `package.json` files of a project, and which of them make a workspace.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::model::launching::{Packages, served_package};
use crate::services::preparing::Task;

/// How deep `packages/**` is looked into.
const DEEPEST: usize = 4;

impl Task<'_> {
    /// The folder of the package the command runs a script of, and whether that is a development
    /// server.
    pub(in crate::services::preparing) fn served_package(&self) -> (PathBuf, bool) {
        let packages = Packages {
            read: &read,
            root: &root,
            members: &members,
        };
        served_package(
            &self.spec.program,
            &self.spec.args,
            &self.spec.cwd,
            &packages,
        )
    }
}

fn read(folder: &Path) -> Option<Value> {
    let text = fs::read_to_string(folder.join("package.json")).ok()?;
    serde_json::from_str(&text).ok()
}

fn root(folder: &Path) -> PathBuf {
    let mut above = folder.ancestors();
    let found = above.find(|folder| !patterns(folder).is_empty());
    found.unwrap_or(folder).to_path_buf()
}

/// `["packages/*"]` of a `package.json`, or of a `pnpm-workspace.yaml`.
fn patterns(root: &Path) -> Vec<String> {
    let package = read(root).unwrap_or_default();
    let listed = match &package["workspaces"] {
        Value::Object(more) => more.get("packages").and_then(Value::as_array),
        list => list.as_array(),
    };
    if let Some(listed) = listed {
        return listed
            .iter()
            .filter_map(Value::as_str)
            .map(String::from)
            .collect();
    }
    let text = fs::read_to_string(root.join("pnpm-workspace.yaml")).unwrap_or_default();
    listed_packages(&text)
}

/// The items of `packages:`; the rest of the file isn't about them.
fn listed_packages(text: &str) -> Vec<String> {
    let mut lines = text
        .lines()
        .skip_while(|line| !line.starts_with("packages:"));
    lines.next();
    let lines = lines.map(|line| line.split(" #").next().unwrap_or_default().trim());
    let items = lines
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map_while(|line| line.strip_prefix('-'));
    items
        .map(|item| item.trim().trim_matches(['"', '\'']).to_string())
        .collect()
}

fn members(root: &Path) -> Vec<PathBuf> {
    let (without, with): (Vec<_>, Vec<_>) =
        (patterns(root).into_iter()).partition(|pattern| pattern.starts_with('!'));
    let folders = |pattern: &str| {
        let mut found = Vec::new();
        let steps: Vec<&str> = pattern
            .split('/')
            .filter(|it| !["", "."].contains(it))
            .collect();
        walk(root, &steps, DEEPEST, &mut found);
        found
    };
    let mut members: Vec<PathBuf> = with.iter().flat_map(|it| folders(it)).collect();
    let left: Vec<PathBuf> = without.iter().flat_map(|it| folders(&it[1..])).collect();
    members.retain(|member| !left.contains(member) && member.join("package.json").is_file());
    members.sort();
    members.dedup();
    members
}

/// The folders under `folder` that `steps` lead to: `*` is any part of a name, `**` — any folders.
fn walk(folder: &Path, steps: &[&str], deepest: usize, found: &mut Vec<PathBuf>) {
    let Some((step, rest)) = steps.split_first() else {
        found.push(folder.to_path_buf());
        return;
    };
    if !step.contains('*') {
        return walk(&folder.join(step), rest, deepest, found);
    }
    if *step == "**" {
        walk(folder, rest, deepest, found);
    }
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == "node_modules" || name.starts_with('.') || !entry.path().is_dir() {
            continue;
        }
        if *step == "**" && deepest > 0 {
            walk(&entry.path(), steps, deepest - 1, found);
        } else if let Some((start, end)) = step.split_once('*')
            && *step != "**"
            && name.len() >= start.len() + end.len()
            && name.starts_with(start)
            && name.ends_with(end)
        {
            walk(&entry.path(), rest, deepest, found);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_packages_of_a_workspace_are_found() {
        let name = format!("flux-dap-packages-{}", std::process::id());
        let top = std::env::temp_dir().join(name);
        for folder in [
            "apps/web",
            "apps/old",
            "libs/ui/kit",
            "tool",
            "apps/web/node_modules/x",
        ] {
            fs::create_dir_all(top.join(folder)).unwrap();
            fs::write(top.join(folder).join("package.json"), "{}").unwrap();
        }
        fs::create_dir_all(top.join("apps/empty")).unwrap();
        let all = ["apps/web", "libs/ui/kit", "tool"].map(|folder| top.join(folder));
        let yaml = "# ours\npackages:\n  - 'apps/*' # sites\n  - \"libs/**\"\n  - tool\n  \
                    - '!apps/old'\ncatalog:\n  - x\n";
        fs::write(top.join("pnpm-workspace.yaml"), yaml).unwrap();
        assert_eq!(root(&top.join("apps/web")), top);
        assert_eq!(members(&top), all);
        let json = r#"{ "workspaces": { "packages": ["./apps/w*", "libs/*/*", "tool"] } }"#;
        fs::write(top.join("package.json"), json).unwrap();
        assert_eq!(members(&top), all);
        fs::remove_dir_all(&top).ok();
    }
}
