//! Root manifests and one-level directories only. Never invoke project tools during discovery.
use crate::{
    ConfigSource, RunConfig,
    RunKind::{self, *},
    RunLanguage::{self, *},
    load_project_file,
};
use std::{
    collections::BTreeSet,
    fs,
    path::{Component, Path, PathBuf},
};

pub fn load_all(root: &Path) -> Vec<RunConfig> {
    let mut out = load_project_file(root).unwrap_or_default().configs;
    out.extend(detect_project(root));
    out
}

pub fn detect_project(root: &Path) -> Vec<RunConfig> {
    let mut out = Vec::new();
    if root.is_dir() {
        cargo(root, &mut out);
        node(root, &mut out);
        python(root, &mut out);
        go(root, &mut out);
        cmake(root, &mut out);
        make(root, &mut out);
    }
    out
}

fn read(root: &Path, name: &str) -> Option<String> {
    let path = root.join(name);
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > 4 * 1024 * 1024 {
        return None;
    }
    fs::read_to_string(path).ok()
}

fn children(root: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(root)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
}

fn dirs(root: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<_> = children(root)
        .filter(|p| !p.is_symlink() && p.is_dir())
        .collect();
    paths.sort();
    paths
}

fn target(lang: RunLanguage, label: &str, name: &str, kind: RunKind, command: &str) -> RunConfig {
    let tag = match lang {
        Rust => "cargo",
        JavaScript => "node",
        Python => "py",
        Go => "go",
        Cpp => "cmake",
        Make => "make",
        _ => "other",
    };
    RunConfig {
        id: format!("auto-{tag}-{}-{}", kind.as_str(), command.replace(' ', "-")),
        name: name.into(),
        kind,
        language: lang,
        command: command.into(),
        source: ConfigSource::Auto,
        source_label: label.into(),
        ..RunConfig::new_project("", "")
    }
}

fn manifest(root: &Path, name: &str) -> Option<toml::Table> {
    toml::from_str(&read(root, name)?).ok()
}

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

fn cargo(root: &Path, out: &mut Vec<RunConfig>) {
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

fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || "_-.:".contains(c))
}

fn node(root: &Path, out: &mut Vec<RunConfig>) {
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

fn python(root: &Path, out: &mut Vec<RunConfig>) {
    let label = "pyproject.toml";
    if let Some(doc) = manifest(root, label)
        && let Some(scripts) = doc
            .get("project")
            .and_then(|p| p.get("scripts")?.as_table())
    {
        for (name, value) in scripts {
            if safe_name(name) && value.is_str() {
                out.push(target(Python, label, &format!("Python: {name}"), App, name))
            }
        }
    }
    for file in ["main.py", "app.py"] {
        if root.join(file).is_file() {
            out.push(target(
                Python,
                file,
                &format!("Python: {file}"),
                App,
                &format!("python {file}"),
            ))
        }
    }
    let source = ["pytest.ini", label, "setup.cfg", "requirements.txt"]
        .into_iter()
        .find(|f| read(root, f).is_some_and(|s| *f == "pytest.ini" || s.contains("pytest")))
        .or_else(|| root.join("tests").is_dir().then_some("tests/"))
        .or_else(|| {
            children(root)
                .any(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("test_") && n.ends_with(".py"))
                        && p.is_file()
                })
                .then_some("test_*.py")
        });
    if let Some(source) = source {
        let cmd = if !root.join(".venv").is_dir() {
            "pytest"
        } else if cfg!(windows) {
            ".venv/Scripts/pytest.exe"
        } else {
            ".venv/bin/pytest"
        };
        out.push(target(Python, source, "pytest", Test, cmd));
    }
}

fn go(root: &Path, out: &mut Vec<RunConfig>) {
    let label = "go.mod";
    if !root.join(label).is_file() {
        return;
    }
    if root.join("main.go").is_file() {
        out.push(target(Go, label, "Go: main", App, "go run ."))
    }
    for path in dirs(&root.join("cmd"))
        .into_iter()
        .filter(|p| children(p).any(|f| f.extension().is_some_and(|e| e == "go") && f.is_file()))
        .take(6)
    {
        if let Some(name) = path
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|n| safe_name(n))
        {
            out.push(target(
                Go,
                label,
                &format!("Go: {name}"),
                App,
                &format!("go run ./cmd/{name}"),
            ))
        }
    }
    out.push(target(Go, label, "Go: test", Test, "go test ./..."))
}

fn cmake(root: &Path, out: &mut Vec<RunConfig>) {
    let label = "CMakeLists.txt";
    let Some(text) = read(root, label) else {
        return;
    };
    out.push(target(
        Cpp,
        label,
        "CMake: build",
        Script,
        "cmake --build build",
    ));
    if text.lines().any(|l| {
        l.split_once('(').is_some_and(|(s, _)| {
            matches!(
                s.trim().to_ascii_lowercase().as_str(),
                "enable_testing" | "add_test"
            )
        })
    }) {
        out.push(target(
            Cpp,
            label,
            "CTest",
            Test,
            "ctest --test-dir build --output-on-failure",
        ))
    }
}

fn make(root: &Path, out: &mut Vec<RunConfig>) {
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
