use std::path::Path;

use super::files::{folders, read, relative};
use crate::model::manifests::PythonProject;

/// Any of these makes a folder a project of its own.
const MARKS: &[&str] = &[
    ".venv",
    "pyproject.toml",
    "setup.py",
    "setup.cfg",
    "pytest.ini",
    "tox.ini",
    "requirements.txt",
];

/// Where a project names what it needs and sets its tools.
const SETTINGS: &[&str] = &[
    "pyproject.toml",
    "setup.cfg",
    "setup.py",
    "tox.ini",
    "Pipfile",
    "requirements.txt",
    "requirements-dev.txt",
    "requirements-test.txt",
    "dev-requirements.txt",
    "test-requirements.txt",
];

impl PythonProject {
    /// The project the file `path` is in; the one in the window when nothing nearer looks like it.
    pub(in crate::model) fn around(root: &Path, path: &Path) -> Option<Self> {
        let folder = folders(root, path)
            .find(|folder| MARKS.iter().any(|mark| folder.join(mark).exists()))
            .unwrap_or(root);
        Some(Self {
            folder: relative(root, folder)?,
            interpreter: Self::program(root, folder, "python")
                .unwrap_or_else(|| if cfg!(windows) { "python" } else { "python3" }.to_string()),
        })
    }

    /// The program `name` of the virtual environment `folder` uses: its own or one of a folder
    /// above, up to `root`. From `folder`, with `/` between the names.
    pub(in crate::model) fn program(root: &Path, folder: &Path, name: &str) -> Option<String> {
        let inside = if cfg!(windows) {
            format!(".venv/Scripts/{name}.exe")
        } else {
            format!(".venv/bin/{name}")
        };
        folders(root, &folder.join(".venv"))
            .position(|folder| folder.join(&inside).exists())
            .map(|above| format!("{}{inside}", "../".repeat(above)))
    }

    /// Runs the tests, in the same environment as the programs.
    pub(in crate::model) fn pytest(&self) -> [&str; 3] {
        [&self.interpreter, "-m", "pytest"]
    }

    /// Whether the tests of `path` are meant for pytest: it is installed, set up or needed.
    pub(in crate::model) fn has_pytest(root: &Path, path: &Path) -> bool {
        folders(root, path).any(|folder| {
            Self::program(folder, folder, "pytest").is_some()
                || ["pytest.ini", "conftest.py"]
                    .iter()
                    .any(|name| folder.join(name).exists())
                || SETTINGS
                    .iter()
                    .any(|name| read(folder, name).is_some_and(|text| text.contains("pytest")))
        })
    }

    /// Runs the tests where there is no pytest.
    pub(in crate::model) fn unittest(&self) -> [&str; 3] {
        [&self.interpreter, "-m", "unittest"]
    }

    /// By its name, a file pytest looks for tests in.
    pub(in crate::model) fn is_test_file(name: &str) -> bool {
        name.strip_suffix(".py")
            .is_some_and(|name| name.starts_with("test_") || name.ends_with("_test"))
    }
}
