use std::path::{Component, Path, PathBuf};

use super::files::{children, dirs, folders, manifest, read, relative};
use crate::model::manifests::{CargoPackage, CargoTarget};
use crate::model::source::{Source, Syntax};

const MANIFEST: &str = "Cargo.toml";

/// The kinds of targets cargo finds by itself, with their folders and the setting that forbids it.
const FOUND: &[(&str, &str, &str)] = &[
    ("bin", "src/bin", "autobins"),
    ("test", "tests", "autotests"),
    ("example", "examples", "autoexamples"),
    ("bench", "benches", "autobenches"),
];

/// A module of such a name is written, and called by the test harness, with `r#`.
const KEYWORDS: &[&str] = &[
    "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "do", "dyn",
    "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl", "in", "let",
    "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref", "return",
    "static", "struct", "trait", "true", "try", "type", "typeof", "unsafe", "unsized", "use",
    "virtual", "where", "while", "yield",
];

impl CargoPackage {
    pub(in crate::model) fn at(folder: &Path) -> Option<Self> {
        Some(Self {
            manifest: manifest(folder, MANIFEST)?,
            folder: folder.to_path_buf(),
        })
    }

    /// The package `path` is a file of, as cargo looks for it: by the nearest manifest.
    pub(in crate::model) fn around(root: &Path, path: &Path) -> Option<Self> {
        let folder = folders(root, path).find(|folder| folder.join(MANIFEST).is_file())?;
        Self::at(folder)
    }

    pub(in crate::model) fn folder(&self) -> &Path {
        &self.folder
    }

    /// None for a workspace without a package of its own.
    pub(in crate::model) fn name(&self) -> Option<&str> {
        self.manifest.get("package")?.get("name")?.as_str()
    }

    pub(in crate::model) fn workspace(&self) -> Option<&toml::Table> {
        self.manifest.get("workspace")?.as_table()
    }

    /// Paths of a list of the workspace: `members`, `exclude`.
    pub(in crate::model) fn workspace_paths(&self, list: &str) -> Vec<&str> {
        self.workspace()
            .and_then(|workspace| workspace.get(list)?.as_array())
            .into_iter()
            .flatten()
            .filter_map(|path| path.as_str())
            .map(|path| path.trim_start_matches("./").trim_end_matches('/'))
            .collect()
    }

    pub(in crate::model) fn default_run(&self) -> Option<&str> {
        self.manifest.get("package")?.get("default-run")?.as_str()
    }

    /// The folder to call cargo from, relative to `root`: the project itself when it is the
    /// package's workspace, else the package's own.
    pub(in crate::model) fn start_folder(&self, root: &Path) -> String {
        let own = relative(root, &self.folder).unwrap_or_default();
        if own.is_empty() || self.workspace().is_some() {
            return own;
        }
        let between = folders(root, &self.folder)
            .take_while(|folder| *folder != root)
            .filter_map(Self::at)
            .any(|package| package.workspace().is_some());
        let Some(top) = Self::at(root).filter(|top| !between && top.workspace().is_some()) else {
            return own;
        };
        if top.excludes(&own) {
            return own;
        }
        String::new()
    }

    /// The folder `path` is left out of the workspace.
    fn excludes(&self, path: &str) -> bool {
        let excluded = self.workspace_paths("exclude").iter().any(|out| {
            path.strip_prefix(out)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        });
        excluded && !self.workspace_paths("members").contains(&path)
    }

    /// The packages of the workspace, those cargo takes by default first.
    pub(in crate::model) fn members(&self) -> Vec<Self> {
        let mut folders: Vec<PathBuf> = Vec::new();
        for list in ["default-members", "members"] {
            for member in self.workspace_paths(list) {
                for folder in member_folders(&self.folder, member) {
                    let own = relative(&self.folder, &folder).unwrap_or_default();
                    if folder != self.folder && !folders.contains(&folder) && !self.excludes(&own) {
                        folders.push(folder);
                    }
                }
            }
        }
        folders
            .iter()
            .filter_map(|folder| Self::at(folder))
            .collect()
    }

    /// Everything cargo builds of the package: what the manifest names, then what it finds in the
    /// usual places.
    pub(in crate::model) fn targets(&self) -> Vec<CargoTarget> {
        let mut targets: Vec<CargoTarget> = self.library().into_iter().collect();
        for (kind, folder, automatic) in FOUND {
            let mut found = self.found(kind, folder);
            let named = self.manifest.get(*kind).and_then(|named| named.as_array());
            for table in named.into_iter().flatten() {
                if let Some(target) = self.named(kind, folder, table, &found) {
                    found
                        .retain(|other| other.source != target.source && other.name != target.name);
                    targets.push(target);
                }
            }
            let package = self.manifest.get("package");
            let forbidden = package.and_then(|package| package.get(*automatic)?.as_bool());
            if package.is_some() && forbidden != Some(false) {
                targets.extend(found);
            }
        }
        targets
    }

    fn library(&self) -> Option<CargoTarget> {
        let table = self.manifest.get("lib");
        let text = |key| table.and_then(|table| table.get(key)?.as_str());
        let source = match text("path") {
            Some(path) => tidy(path),
            None if self.folder.join("src/lib.rs").is_file() => "src/lib.rs".to_string(),
            None => return None,
        };
        let name = text("name").or(self.name()).unwrap_or_default();
        Some(target("lib", name, source))
    }

    /// `src/bin/one.rs` and `src/bin/two/main.rs`; the package's own program is `src/main.rs`.
    fn found(&self, kind: &'static str, folder: &str) -> Vec<CargoTarget> {
        let mut found = Vec::new();
        if kind == "bin"
            && let Some(name) = self.name()
            && self.folder.join("src/main.rs").is_file()
        {
            found.push(target(kind, name, "src/main.rs".to_string()));
        }
        let mut names: Vec<(String, String)> = Vec::new();
        for path in children(&self.folder.join(folder)) {
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if let Some(name) = name.strip_suffix(".rs").filter(|_| path.is_file()) {
                names.push((name.to_string(), format!("{folder}/{name}.rs")));
            } else if path.join("main.rs").is_file() {
                names.push((name.to_string(), format!("{folder}/{name}/main.rs")));
            }
        }
        names.sort();
        found.extend(
            names
                .into_iter()
                .map(|(name, source)| target(kind, &name, source)),
        );
        found
    }

    /// `[[bin]]`; without a path it is the file cargo would find by its name.
    fn named(
        &self,
        kind: &'static str,
        folder: &str,
        table: &toml::Value,
        found: &[CargoTarget],
    ) -> Option<CargoTarget> {
        let name = table.get("name")?.as_str()?;
        let source = match table.get("path").and_then(|path| path.as_str()) {
            Some(path) => tidy(path),
            None => found
                .iter()
                .find(|target| target.name == name)
                .map(|target| target.source.clone())
                .unwrap_or_else(|| format!("{folder}/{name}.rs")),
        };
        let features = table
            .get("required-features")
            .and_then(|features| features.as_array())
            .into_iter()
            .flatten()
            .filter_map(|feature| feature.as_str().map(String::from))
            .collect();
        Some(CargoTarget {
            harness: table.get("harness").and_then(|own| own.as_bool()) != Some(false),
            features,
            ..target(kind, name, source)
        })
    }

    /// The target the file `file` of the package belongs to, and the modules on the way to it.
    pub(in crate::model) fn target_of(&self, file: &str) -> Option<(CargoTarget, Vec<String>)> {
        let mut targets = self.targets();
        if let Some(root) = targets.iter().position(|target| target.source == file) {
            return Some((targets.swap_remove(root), Vec::new()));
        }
        // The roots nearest to the file: `src/bin/tool/main.rs` rather than `src/main.rs`.
        let nearest = targets
            .iter()
            .filter_map(|target| Some(within(&target.source, file)?.0))
            .max()?;
        targets.retain(|target| within(&target.source, file).is_some_and(|(at, _)| at == nearest));
        let (_, inside) = within(&targets.first()?.source, file)?;
        let mut modules: Vec<String> = inside
            .strip_suffix(".rs")?
            .split('/')
            .map(|name| match KEYWORDS.contains(&name) {
                true => format!("r#{name}"),
                false => name.to_string(),
            })
            .collect();
        if modules.last().is_some_and(|name| name == "r#mod") {
            modules.pop();
        }
        let first = modules.first()?.trim_start_matches("r#").to_string();
        let declares = |target: &CargoTarget| {
            read(&self.folder, &target.source).is_some_and(|root| declares_module(&root, &first))
        };
        let owner = match targets.iter().position(declares) {
            Some(owner) => owner,
            // A program of one file has no modules; the others may name them in a macro.
            None if ["tests", "examples", "benches", "src/bin"]
                .iter()
                .any(|folder| {
                    targets[0].source.rsplit_once('/').map(|way| way.0) == Some(folder)
                }) =>
            {
                return None;
            }
            None => 0,
        };
        Some((targets.swap_remove(owner), modules))
    }
}

/// The file from the folder of the root file `source`, and how deep that folder is.
fn within<'a>(source: &str, file: &'a str) -> Option<(usize, &'a str)> {
    let folder = source.rsplit_once('/').map_or("", |(folder, _)| folder);
    let inside = match folder {
        "" => file,
        folder => file.strip_prefix(folder)?.strip_prefix('/')?,
    };
    Some((folder.len(), inside))
}

fn declares_module(root: &str, name: &str) -> bool {
    if !root.contains(name) {
        return false;
    }
    let root = Source::read(root, Syntax::Rust);
    (0..root.len()).any(|at| {
        root.is_word(at, "mod")
            && root.word(at + 1).map(|own| own.trim_start_matches("r#")) == Some(name)
            && (root.is_sign(at + 2, b';') || root.is_sign(at + 2, b'{'))
    })
}

fn target(kind: &'static str, name: &str, source: String) -> CargoTarget {
    CargoTarget {
        kind,
        name: name.to_string(),
        source,
        harness: true,
        features: Vec::new(),
    }
}

fn tidy(path: &str) -> String {
    path.replace('\\', "/").trim_start_matches("./").to_string()
}

/// The folders a path of the workspace's list stands for: its last name may be a pattern.
fn member_folders(top: &Path, member: &str) -> Vec<PathBuf> {
    let mut path = top.to_path_buf();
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
    if path == top || !pattern.contains(['*', '?', '[']) {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn package(files: &[(&str, &str)]) -> (tempfile::TempDir, CargoPackage) {
        let dir = tempfile::tempdir().unwrap();
        for (name, text) in files {
            let path = dir.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let package = CargoPackage::at(dir.path()).unwrap();
        (dir, package)
    }

    #[test]
    fn targets_of_the_manifest_and_of_the_usual_places() {
        let (_dir, package) = package(&[
            (
                "Cargo.toml",
                "[package]\nname = \"orbit\"\n[[bin]]\nname = \"two\"\nrequired-features = [\"x\"]\n\
                 [[test]]\nname = \"all\"\npath = \"./checks/all.rs\"\nharness = false\n[[bin]]\npath = \"x.rs\"\n",
            ),
            ("src/main.rs", "mod r#app;"),
            ("src/lib.rs", "// mod app;\nmod core { }"),
            ("src/bin/one.rs", ""),
            ("src/bin/two/main.rs", ""),
            ("tests/api.rs", "mod common;"),
            ("tests/other.rs", ""),
        ]);
        let targets = package.targets();
        let seen: Vec<_> = targets
            .iter()
            .map(|target| (target.kind, target.name.as_str(), target.source.as_str()))
            .collect();
        assert_eq!(
            seen,
            [
                ("lib", "orbit", "src/lib.rs"),
                ("bin", "two", "src/bin/two/main.rs"),
                ("bin", "orbit", "src/main.rs"),
                ("bin", "one", "src/bin/one.rs"),
                ("test", "all", "checks/all.rs"),
                ("test", "api", "tests/api.rs"),
                ("test", "other", "tests/other.rs"),
            ]
        );
        assert_eq!(targets[1].features, ["x"]);
        assert!(!targets[4].harness);
        let of = |file: &str| {
            package
                .target_of(file)
                .map(|(target, modules)| (target.source, modules.join("::")))
        };
        for (file, source, modules) in [
            ("src/main.rs", "src/main.rs", ""),
            ("src/app/view.rs", "src/main.rs", "app::view"),
            ("src/core/mod.rs", "src/lib.rs", "core"),
            ("src/unknown.rs", "src/lib.rs", "unknown"),
            ("src/core/ref.rs", "src/lib.rs", "core::r#ref"),
            ("src/bin/two/part.rs", "src/bin/two/main.rs", "part"),
            ("tests/common/mod.rs", "tests/api.rs", "common"),
            ("checks/deep.rs", "checks/all.rs", "deep"),
        ] {
            assert_eq!(of(file), Some((source.into(), modules.into())), "{file}");
        }
        for file in [
            "build.rs",
            "tests/lost.rs",
            "src/notes.txt",
            "xtask/main.rs",
        ] {
            assert_eq!(of(file), None, "{file}");
        }
    }
}
