use crate::model::manifests::{children, read};
use crate::{SourcePlace, TargetKind, TestId, detect_targets};
use flux_platform::path_style::canonicalize;
use std::path::{Component, Path, PathBuf};

pub(super) fn project_path(root: &Path, path: &Path) -> Option<PathBuf> {
    let relative = path.strip_prefix(root).ok()?;
    if relative
        .components()
        .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
    {
        return None;
    }
    let actual = canonicalize(path).ok()?;
    let base = canonicalize(root).ok()?;
    let relative = actual.strip_prefix(&base).ok()?;
    Some(root.join(relative))
}

/// Find a declaration for a result or its closest parameterized parent. Reads files off the UI thread.
pub fn locate_test(root: &Path, test: &TestId) -> Option<SourcePlace> {
    let scope = Path::new(&test.scope);
    if scope.is_absolute()
        || scope.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::Prefix(_) | Component::RootDir
            )
        })
    {
        return None;
    }
    let path = project_path(root, &root.join(scope))?;
    let mut files = vec![];
    if path.is_dir() {
        files.extend(
            children(&path)
                .filter(|p| p.to_string_lossy().ends_with("_test.go"))
                .take(1024),
        );
    } else {
        files.push(path.clone());
        if path.extension().is_some_and(|ext| ext == "rs") {
            let mut folder = path.parent()?.to_owned();
            if !matches!(path.file_name()?.to_str()?, "lib.rs" | "main.rs" | "mod.rs") {
                folder.push(path.file_stem()?)
            }
            for part in test.path.iter().take(64) {
                if part.is_empty() || !part.chars().all(|c| c.is_alphanumeric() || c == '_') {
                    break;
                }
                folder.push(part);
                files.push(folder.with_extension("rs"));
                files.push(folder.join("mod.rs"));
            }
        }
    }
    let mut best = None;
    let mut length = 0;
    for file in files {
        let Some(file) = project_path(root, &file) else {
            continue;
        };
        let Some(text) = read(root, file.strip_prefix(root).ok()?.to_str()?) else {
            continue;
        };
        for target in detect_targets(root, &file, &text).targets {
            if target.kind != TargetKind::Test {
                continue;
            }
            if let Some(id) = target.test
                && id.contains(test)
                && id.path.len() > length
            {
                let place = SourcePlace {
                    path: file.clone(),
                    line: u32::try_from(target.line + 1).ok(),
                    column: None,
                };
                if id == *test {
                    return Some(place);
                }
                best = Some(place);
                length = id.path.len();
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_go_subtests_and_external_rust_modules() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::write(
            root.join("a_test.go"),
            "package a\nfunc TestA(t *testing.T){\nt.Run(\"one two\",func(t *testing.T){})\n}",
        )
        .unwrap();
        let test = TestId::new(".", ["TestA", "one_two"]);
        assert_eq!(locate_test(root, &test).unwrap().line, Some(3));
        std::fs::create_dir(root.join("src")).unwrap();
        std::fs::write(
            root.join("Cargo.toml"),
            "[package]\nname='sample'\nversion='0.1.0'",
        )
        .unwrap();
        std::fs::write(root.join("src/lib.rs"), "mod a;").unwrap();
        std::fs::write(root.join("src/a.rs"), "#[test]\nfn sample(){}").unwrap();
        let test = TestId::new("src/lib.rs", ["a", "sample"]);
        assert_eq!(locate_test(root, &test).unwrap().line, Some(2));
    }
}
