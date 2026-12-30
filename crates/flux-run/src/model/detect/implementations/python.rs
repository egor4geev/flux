use std::path::Path;

use super::target::{safe_name, target};
use crate::RunConfig;
use crate::RunKind::*;
use crate::RunLanguage::*;
use crate::model::manifests::{children, manifest, read};

pub(super) fn python(root: &Path, out: &mut Vec<RunConfig>) {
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
