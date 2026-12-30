use std::path::Path;

use super::target::{safe_name, target};
use crate::RunConfig;
use crate::RunKind::*;
use crate::RunLanguage::*;
use crate::model::manifests::{PythonProject, children, dirs, manifest, read};

pub(super) fn python(root: &Path, out: &mut Vec<RunConfig>) {
    let label = "pyproject.toml";
    let Some(project) = PythonProject::around(root, &root.join(label)) else {
        return;
    };
    if let Some(doc) = manifest(root, label)
        && let Some(scripts) = doc
            .get("project")
            .and_then(|p| p.get("scripts")?.as_table())
    {
        for (name, value) in scripts {
            if safe_name(name) && value.is_str() {
                let command = PythonProject::program(root, root, name);
                let command = command.unwrap_or_else(|| name.clone());
                out.push(target(
                    Python,
                    label,
                    &format!("Python: {name}"),
                    App,
                    &command,
                ))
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
                &format!("{} {file}", project.interpreter),
            ))
        }
    }
    let source = ["pytest.ini", label, "setup.cfg", "requirements.txt"]
        .into_iter()
        .find(|f| read(root, f).is_some_and(|s| *f == "pytest.ini" || s.contains("pytest")))
        .or_else(|| {
            let tests = root.join("tests");
            let inside = || dirs(&tests).iter().any(|folder| has_tests(folder));
            (has_tests(&tests) || inside()).then_some("tests/")
        })
        .or_else(|| has_tests(root).then_some("test_*.py"));
    if let Some(source) = source {
        let command = project.pytest().join(" ");
        out.push(target(Python, source, "pytest", Test, &command));
    }
}

/// The folder has files pytest takes for tests.
fn has_tests(folder: &Path) -> bool {
    children(folder).any(|path| {
        path.file_name()
            .and_then(|name| name.to_str())
            .is_some_and(PythonProject::is_test_file)
            && path.is_file()
    })
}
