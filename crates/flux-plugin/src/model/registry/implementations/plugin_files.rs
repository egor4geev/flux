use std::borrow::Cow;
use std::path::{Path, PathBuf};

use crate::model::registry::PluginFiles;

impl PluginFiles {
    /// A file by its path relative to the plugin's folder (`icons/todo.svg`).
    pub fn read(&self, relative: &str) -> Option<Cow<'static, [u8]>> {
        match self {
            PluginFiles::Disk(_) => std::fs::read(self.path(relative)?).ok().map(Cow::Owned),
            PluginFiles::Embedded(files) => files
                .iter()
                .find(|(path, _)| *path == relative)
                .map(|(_, bytes)| Cow::Borrowed(*bytes)),
        }
    }

    /// Where a file of a plugin on disk is (`None` for an embedded plugin): the plugin's own files
    /// only — no `..`, no absolute paths.
    pub fn path(&self, relative: &str) -> Option<PathBuf> {
        let PluginFiles::Disk(dir) = self else {
            return None;
        };
        let relative = Path::new(relative);
        if relative.is_absolute()
            || relative
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return None;
        }
        Some(dir.join(relative))
    }

    /// The files right inside a folder of the plugin (`locales/`), as relative paths.
    pub fn list(&self, folder: &str) -> Vec<String> {
        match self {
            PluginFiles::Disk(dir) => std::fs::read_dir(dir.join(folder))
                .into_iter()
                .flatten()
                .flatten()
                .filter(|entry| entry.path().is_file())
                .map(|entry| format!("{folder}{}", entry.file_name().to_string_lossy()))
                .collect(),
            PluginFiles::Embedded(files) => files
                .iter()
                .map(|(path, _)| *path)
                .filter(|path| {
                    path.strip_prefix(folder)
                        .is_some_and(|rest| !rest.is_empty() && !rest.contains('/'))
                })
                .map(str::to_string)
                .collect(),
        }
    }

    /// The folder on disk; none for a bundled plugin.
    pub fn dir(&self) -> Option<&Path> {
        match self {
            PluginFiles::Disk(dir) => Some(dir),
            PluginFiles::Embedded(_) => None,
        }
    }
}
