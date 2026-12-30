//! Rust: `fn main`, tests and the modules that hold them.

use std::path::Path;

use crate::api::{
    ConfigSource, FileTargets, RunConfig, RunKind, RunLanguage, RunTarget, TargetKind, TestId,
};
use crate::model::targets::RustUnit;

pub(super) fn targets(root: &Path, path: &Path, text: &str) -> FileTargets {
    let Some(unit) = unit(root, path) else {
        return FileTargets::default();
    };
    let mut targets = Vec::new();
    // The modules open at this line, with the depth of braces they close at.
    let mut modules: Vec<(String, usize, usize)> = Vec::new();
    let mut with_tests = Vec::new();
    // The test or the program open at this line: its place in `targets`, and the same depth.
    let mut open: Option<(usize, usize)> = None;
    let mut depth = 0;
    let mut is_test = false;
    for (line, raw) in text.lines().enumerate() {
        let code = raw.trim();
        let test_attribute = code.starts_with("#[test]")
            || (code.starts_with("#[") && code.contains("::test") && !code.contains("cfg"));
        is_test |= test_attribute;
        let words = code.trim_start_matches("pub ").trim_start_matches("async ");
        if let Some(name) = named(words, "mod ")
            && code.ends_with('{')
        {
            modules.push((name.to_string(), depth, line));
        }
        if let Some(name) = named(words, "fn ") {
            let way = unit
                .modules
                .iter()
                .cloned()
                .chain(modules.iter().map(|(module, ..)| module.clone()));
            if is_test {
                let id = TestId::new(unit.scope.clone(), way.chain([name.to_string()]));
                open = Some((targets.len(), depth));
                targets.push(target(&unit, line, TargetKind::Test, name, Some(id)));
                with_tests.extend(modules.iter().map(|(_, _, line)| *line));
            } else if name == "main" && modules.is_empty() && unit.modules.is_empty() {
                open = Some((targets.len(), depth));
                targets.push(target(&unit, line, TargetKind::Main, name, None));
            }
            is_test = false;
        }
        for c in code.chars() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth = depth.saturating_sub(1);
                    if let Some((index, _)) = open.take_if(|(_, at)| *at == depth) {
                        targets[index].end = line;
                    }
                    if let Some((name, at, start)) = modules.last().cloned()
                        && at == depth
                    {
                        if with_tests.contains(&start) {
                            let way = unit
                                .modules
                                .iter()
                                .cloned()
                                .chain(modules.iter().map(|(module, ..)| module.clone()));
                            let id = TestId::new(unit.scope.clone(), way);
                            targets.push(RunTarget {
                                end: line,
                                ..target(&unit, start, TargetKind::Suite, &name, Some(id))
                            });
                        }
                        modules.pop();
                    }
                }
                _ => {}
            }
        }
    }
    targets.sort_by_key(|target| target.line);
    let has_tests = targets.iter().any(|target| target.test.is_some());
    let all_tests = has_tests.then(|| {
        let id = TestId::new(unit.scope.clone(), unit.modules.iter().cloned());
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        target(&unit, 0, TargetKind::Suite, &name, Some(id))
    });
    FileTargets { targets, all_tests }
}

/// The name after `keyword` at the start of a line.
fn named<'a>(code: &'a str, keyword: &str) -> Option<&'a str> {
    let rest = code.strip_prefix(keyword)?;
    let end = rest
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    (end > 0).then(|| &rest[..end])
}

fn target(
    unit: &RustUnit,
    line: usize,
    kind: TargetKind,
    name: &str,
    test: Option<TestId>,
) -> RunTarget {
    let mut args = vec![
        if test.is_some() { "test" } else { "run" }.to_string(),
        "-p".to_string(),
        unit.package.clone(),
    ];
    args.extend(unit.choice.iter().cloned());
    if let Some(test) = test.as_ref().filter(|test| !test.path.is_empty()) {
        args.push("--".to_string());
        if kind == TargetKind::Test {
            args.push("--exact".to_string());
            args.push(test.path.join("::"));
        } else {
            args.push(format!("{}::", test.path.join("::")));
        }
    }
    let id = match &test {
        Some(test) => format!("mark-{}-{}", test.scope, test.path.join("::")),
        None => format!("mark-{}-main", unit.scope),
    };
    RunTarget {
        line,
        end: line,
        kind,
        name: name.to_string(),
        config: RunConfig {
            id,
            name: name.to_string(),
            kind: if test.is_some() {
                RunKind::Test
            } else {
                RunKind::App
            },
            language: RunLanguage::Rust,
            source: ConfigSource::Auto,
            source_label: unit.scope.clone(),
            command: "cargo".into(),
            args,
            cwd: Some(match unit.folder.as_str() {
                "" => "${projectRoot}".to_string(),
                folder => folder.to_string(),
            }),
            pre_launch: None,
            env: Vec::new(),
        },
        test,
    }
}

fn unit(root: &Path, path: &Path) -> Option<RustUnit> {
    let folder = path
        .ancestors()
        .skip(1)
        .take_while(|folder| folder.starts_with(root))
        .find(|folder| package_name(folder).is_some())?;
    let package = package_name(folder)?;
    let inside: Vec<String> = path
        .strip_prefix(folder)
        .ok()?
        .iter()
        .map(|part| part.to_string_lossy().into_owned())
        .collect();
    let inside: Vec<&str> = inside.iter().map(String::as_str).collect();
    let (choice, target_root, modules): (Vec<String>, String, &[&str]) = match inside.as_slice() {
        ["src", "bin", file] => (choose("--bin", stem(file)), format!("src/bin/{file}"), &[]),
        ["src", rest @ ..] => {
            let library = folder.join("src/lib.rs").is_file() && *rest != ["main.rs"];
            match library {
                true => (vec!["--lib".into()], "src/lib.rs".into(), rest),
                false => (choose("--bin", &package), "src/main.rs".into(), rest),
            }
        }
        ["tests", file] => (choose("--test", stem(file)), format!("tests/{file}"), &[]),
        ["tests", name, rest @ ..] => (
            choose("--test", name),
            format!("tests/{name}/main.rs"),
            rest,
        ),
        _ => return None,
    };
    let mut modules: Vec<String> = modules.iter().map(|name| stem(name).to_string()).collect();
    if matches!(
        modules.last().map(String::as_str),
        Some("mod" | "lib" | "main")
    ) {
        modules.pop();
    }
    let folder = folder
        .strip_prefix(root)
        .ok()?
        .to_string_lossy()
        .replace('\\', "/");
    let scope = match folder.as_str() {
        "" => target_root,
        folder => format!("{folder}/{target_root}"),
    };
    Some(RustUnit {
        package,
        folder: if root.join("Cargo.toml").is_file() {
            String::new()
        } else {
            folder
        },
        choice,
        scope,
        modules,
    })
}

fn choose(kind: &str, name: &str) -> Vec<String> {
    vec![kind.to_string(), name.to_string()]
}

fn stem(file: &str) -> &str {
    file.strip_suffix(".rs").unwrap_or(file)
}

/// The name of the package whose manifest is in `folder`.
fn package_name(folder: &Path) -> Option<String> {
    let manifest = std::fs::read_to_string(folder.join("Cargo.toml")).ok()?;
    let manifest: toml::Table = toml::from_str(&manifest).ok()?;
    Some(manifest.get("package")?.get("name")?.as_str()?.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tests_their_modules_and_main() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("crates/core/src")).unwrap();
        std::fs::write(
            root.join("Cargo.toml"),
            "[workspace]\nmembers = [\"crates/*\"]\n",
        )
        .unwrap();
        std::fs::write(
            root.join("crates/core/Cargo.toml"),
            "[package]\nname = \"orbit-core\"\n",
        )
        .unwrap();
        std::fs::write(root.join("crates/core/src/lib.rs"), "").unwrap();
        let path = root.join("crates/core/src/parser.rs");
        let text = "fn helper() {}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn reads() {\n        assert!(true);\n    }\n\n    #[tokio::test]\n    async fn waits() {}\n}\n";
        let found = targets(root, &path, text);
        let seen: Vec<_> = found
            .targets
            .iter()
            .map(|target| (target.line, target.end, target.kind, target.name.as_str()))
            .collect();
        assert_eq!(
            seen,
            [
                (3, 13, TargetKind::Suite, "tests"),
                (7, 9, TargetKind::Test, "reads"),
                (12, 12, TargetKind::Test, "waits"),
            ]
        );
        let reads = &found.targets[1];
        assert_eq!(
            reads.test,
            Some(TestId::new(
                "crates/core/src/lib.rs",
                ["parser", "tests", "reads"]
            ))
        );
        assert_eq!(
            reads.config.display_command(),
            "cargo test -p orbit-core --lib -- --exact parser::tests::reads"
        );
        assert_eq!(
            found.all_tests.unwrap().config.display_command(),
            "cargo test -p orbit-core --lib -- parser::"
        );
        assert!(targets(root, &path, "fn helper() {}\n").all_tests.is_none());

        let main = root.join("crates/core/src/main.rs");
        let found = targets(root, &main, "fn main() {}\n");
        assert_eq!(
            found.targets[0].config.display_command(),
            "cargo run -p orbit-core --bin orbit-core"
        );
    }
}
