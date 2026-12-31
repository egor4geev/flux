//! Programs that aren't language servers: a debug adapter, and the Node.js that runs one. They live
//! in the same folder, under the same locks.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use serde_json::Value;

use crate::config::Install;
use crate::services::install::{
    Installer, NO_DIRECTORY, NodePaths, Progress, PythonVersion, Sources, WINDOWS, check_recipe,
    command_path, dir, is_executable, package_home, recipe_key,
};

/// The program `name` by its recipe: what is installed already, or what gets installed now. Its
/// entry: the file, or the folder, that is started. Blocking, like [`install`]; `Err` — words for the
/// user.
///
/// [`install`]: crate::services::install::install
pub fn tool(
    name: &str,
    recipe: &Install,
    progress: &(dyn Fn(Progress) + Sync),
    cancel: &AtomicBool,
) -> Result<PathBuf, String> {
    tool_for(name, recipe, None, progress, cancel)
}

/// [`tool`] of a Python package, for the Python that is going to run it.
pub fn tool_for_python(
    name: &str,
    recipe: &Install,
    python: PythonVersion,
    progress: &(dyn Fn(Progress) + Sync),
    cancel: &AtomicBool,
) -> Result<PathBuf, String> {
    tool_for(name, recipe, Some(python), progress, cancel)
}

fn tool_for(
    name: &str,
    recipe: &Install,
    python: Option<PythonVersion>,
    progress: &(dyn Fn(Progress) + Sync),
    cancel: &AtomicBool,
) -> Result<PathBuf, String> {
    let dir = dir().ok_or(NO_DIRECTORY)?;
    let sources = Sources::default();
    Installer {
        dir,
        sources,
        progress,
        cancel,
    }
    .install_tool(name, recipe, python)
}

/// Where the program is, if it is installed by this recipe. Reads the disk, starts nothing.
pub fn installed_tool(name: &str, recipe: &Install) -> Option<PathBuf> {
    entry_in(&dir()?, name, recipe, None)
}

/// The folder a program Flux installed is in, by its entry ([`tool`]).
pub fn tool_dir(entry: &Path) -> Option<PathBuf> {
    let dir = dir()?;
    let folder = entry.strip_prefix(&dir).ok()?.components().next()?;
    Some(dir.join(folder))
}

/// Flux's own Node.js: its program, downloaded the first time it is needed.
pub fn node(progress: &(dyn Fn(Progress) + Sync), cancel: &AtomicBool) -> Result<PathBuf, String> {
    let dir = dir().ok_or(NO_DIRECTORY)?;
    let sources = Sources::default();
    let home = Installer {
        dir,
        sources,
        progress,
        cancel,
    }
    .ensure_node()?;
    Ok(NodePaths::of(&home, WINDOWS).node)
}

impl Installer<'_> {
    pub(in crate::services::install) fn install_tool(
        &self,
        name: &str,
        recipe: &Install,
        python: Option<PythonVersion>,
    ) -> Result<PathBuf, String> {
        let installed = || entry_in(&self.dir, name, recipe, python);
        if let Some(entry) = installed() {
            return Ok(entry);
        }
        self.check_cancel()?;
        // It is asked for in time: a Python that is there needs no other.
        if python.is_none() || !matches!(recipe, Install::PyPi { .. }) {
            check_recipe(recipe)?;
        }
        fs::create_dir_all(&self.dir)
            .map_err(|err| format!("Can't create {}: {err}", self.dir.display()))?;
        self.clean_temp();
        let _lock = self.lock(name)?;
        // Another window or Flux process may have installed it while we waited.
        if let Some(entry) = installed() {
            return Ok(entry);
        }
        match recipe {
            Install::PyPi { package, entry } => {
                self.python_package(name, package, entry, &recipe_key(recipe), python)?;
            }
            _ => self.run_recipe(name, recipe)?,
        }
        installed().ok_or_else(|| format!("Can't install {name}"))
    }
}

/// The entry of `name` under `dir`, if it is there and made from this recipe.
pub(in crate::services::install) fn entry_in(
    dir: &Path,
    name: &str,
    recipe: &Install,
    python: Option<PythonVersion>,
) -> Option<PathBuf> {
    let key = recipe_key(recipe);
    if let Install::PyPi { entry, .. } = recipe {
        let entry = package_home(dir, name, &key, python)?.join(entry);
        return entry.exists().then_some(entry);
    }
    let own = read_manifest(&dir.join(name))?;
    let path = command_path(dir, name, recipe);
    let node = matches!(recipe, Install::Npm { .. });
    let ready = !node || is_executable(&NodePaths::of(&dir.join("node"), WINDOWS).node);
    (own["recipe"].as_str() == Some(&key) && ready && is_there(recipe, &path)).then_some(path)
}

/// `path` is what the recipe has installed: a program, or whatever file an archive is started by.
pub(in crate::services::install) fn is_there(recipe: &Install, path: &Path) -> bool {
    match recipe {
        Install::GitHubArchive { .. } | Install::PyPi { .. } => path.exists(),
        _ => is_executable(path),
    }
}

/// The folders of `name`: its own and those of its older versions, with their `install.json`.
pub(in crate::services::install) fn tool_homes(dir: &Path, name: &str) -> Vec<(PathBuf, Value)> {
    let older = format!("{name}-");
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            let folder = entry.file_name().to_string_lossy().into_owned();
            folder == name
                || (folder.strip_prefix(&older))
                    .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
        })
        .filter_map(|entry| {
            let home = entry.path();
            let manifest = read_manifest(&home)?;
            Some((home, manifest))
        })
        .collect()
}

fn read_manifest(home: &Path) -> Option<Value> {
    let manifest = fs::read_to_string(home.join("install.json")).ok()?;
    serde_json::from_str(&manifest).ok()
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use serde_json::json;

    use super::*;
    use crate::services::install::{Fixture, UNSUPPORTED};

    fn installer<'a>(dir: &Path, fixture: &Fixture, cancel: &'a AtomicBool) -> Installer<'a> {
        Installer {
            dir: dir.to_path_buf(),
            sources: fixture.sources(),
            progress: &|_| {},
            cancel,
        }
    }

    #[test]
    #[cfg(unix)]
    fn an_old_python_has_a_package_of_its_own() {
        let fixture = Fixture::new();
        let mut releases = serde_json::Map::new();
        for (version, requires) in [("1.8.21", ">=3.8"), ("1.8.23", ">=3.10")] {
            let file = format!("dbg-{version}-py3-none-any.whl");
            let zip = fixture.zip("dl/dbg.zip", &[("dbg/adapter/__main__.py", version)]);
            let wheel = fixture.root.path().join("dl").join(&file);
            fs::rename(zip, &wheel).unwrap();
            releases.insert(
                version.into(),
                json!([{
                    "filename": file,
                    "requires_python": requires,
                    "url": fixture.url(&format!("dl/{file}")),
                    "digests": { "sha256": crate::services::install::sha256(&wheel).unwrap() },
                }]),
            );
        }
        fixture.write("pypi/dbg/json", json!({ "releases": releases }).to_string());
        let recipe = Install::PyPi {
            package: "dbg".into(),
            entry: "dbg/adapter".into(),
        };
        let dir = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(false);
        let installer = installer(dir.path(), &fixture, &cancel);
        let install = |python| installer.install_tool("dbg", &recipe, Some(python));
        let old = install([3, 9, 6]).unwrap();
        assert_eq!(old, dir.path().join("dbg-1.8.21/dbg/adapter"));
        let new = install([3, 12, 1]).unwrap();
        assert_eq!(new, dir.path().join("dbg/dbg/adapter"));
        // Both stay, and neither needs the network again.
        fs::remove_dir_all(fixture.root.path().join("pypi")).unwrap();
        assert_eq!(install([3, 9, 0]).unwrap(), old);
        assert_eq!(install([3, 8, 0]).unwrap(), old);
        assert_eq!(install([3, 14, 0]).unwrap(), new);
        assert_eq!(entry_in(dir.path(), "dbg", &recipe, None), Some(new));
        assert!(install([3, 7, 0]).is_err());
    }

    #[test]
    fn a_system_without_an_archive_is_told_so() {
        let fixture = Fixture::new();
        let dir = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(false);
        let recipe = Install::GitHubArchive {
            repo: "acme/tool".into(),
            assets: [("plan9-mips".to_string(), "tool.zip".to_string())].into(),
            entry: "tool".into(),
        };
        let installer = installer(dir.path(), &fixture, &cancel);
        let error = installer.install_tool("tool", &recipe, None).unwrap_err();
        assert_eq!(error, UNSUPPORTED);
    }
}
