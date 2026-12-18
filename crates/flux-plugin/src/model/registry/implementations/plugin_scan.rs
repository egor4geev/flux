//! Finding plugins: bundled into Flux, installed, under development.

use std::path::{Path, PathBuf};

use crate::api::{Bundled, PluginSource, Scan, ScanError};
use crate::locales::Locales;
use crate::manifest::Manifest;
use crate::model::registry::{PluginEntry, PluginFiles};

/// The manifest's file name in a plugin's folder.
pub const MANIFEST: &str = "flux-plugin.toml";

/// All the plugins: the bundled ones, the installed ones (`paths::plugins_dir()`), and the
/// folders under development.
pub fn scan(bundled: &[Bundled], dev: &[PathBuf]) -> Scan {
    scan_dirs(bundled, &crate::paths::plugins_dir(), dev)
}

/// [`scan`] with the folder of installed plugins given.
pub(crate) fn scan_dirs(bundled: &[Bundled], installed: &Path, dev: &[PathBuf]) -> Scan {
    let mut scan = Scan::default();
    let add = |entry: PluginEntry, scan: &mut Scan| {
        // A later source overrides an earlier one with the same id.
        scan.plugins.retain(|known| known.id() != entry.id());
        scan.plugins.push(entry);
    };
    for plugin in bundled {
        match load_bundled(plugin) {
            Ok(entry) => add(entry, &mut scan),
            Err(message) => scan.errors.push(ScanError {
                path: PathBuf::from("<bundled>"),
                message,
            }),
        }
    }
    let mut folders: Vec<PathBuf> = std::fs::read_dir(installed)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join(MANIFEST).is_file())
        .collect();
    folders.sort();
    for folder in folders {
        match load_dir(&folder, PluginSource::Installed) {
            Ok(entry) => add(entry, &mut scan),
            Err(message) => scan.errors.push(ScanError {
                path: folder,
                message,
            }),
        }
    }
    for folder in dev {
        match load_dir(folder, PluginSource::Dev) {
            Ok(entry) => add(entry, &mut scan),
            Err(message) => scan.errors.push(ScanError {
                path: folder.clone(),
                message,
            }),
        }
    }
    let rank = |entry: &PluginEntry| entry.source != PluginSource::Bundled;
    scan.plugins
        .sort_by_cached_key(|entry| (rank(entry), entry.manifest.name.to_lowercase()));
    scan
}

/// A plugin in a folder: its manifest, translations, and what keeps it from running.
pub fn load_dir(dir: &Path, source: PluginSource) -> Result<PluginEntry, String> {
    let text =
        std::fs::read_to_string(dir.join(MANIFEST)).map_err(|err| format!("{MANIFEST}: {err}"))?;
    let manifest = Manifest::parse(&text).map_err(|err| format!("{MANIFEST}: {err}"))?;
    Ok(entry(
        manifest,
        PluginFiles::Disk(dir.to_path_buf()),
        source,
    ))
}

/// A bundled plugin from its embedded files.
pub fn load_bundled(bundled: &Bundled) -> Result<PluginEntry, String> {
    let files = PluginFiles::Embedded(bundled.files);
    let bytes = files
        .read(MANIFEST)
        .ok_or_else(|| format!("{MANIFEST} is missing"))?;
    let text = std::str::from_utf8(&bytes).map_err(|err| format!("{MANIFEST}: {err}"))?;
    let manifest = Manifest::parse(text).map_err(|err| format!("{MANIFEST}: {err}"))?;
    Ok(entry(manifest, files, PluginSource::Bundled))
}

fn entry(manifest: Manifest, files: PluginFiles, source: PluginSource) -> PluginEntry {
    let locales = Locales::load(&files);
    let problem = if !crate::supports_api(&manifest.api) {
        Some(format!(
            "Built for plugin API {}; this Flux runs {}",
            manifest.api,
            crate::SUPPORTED_API_VERSIONS.join(", ")
        ))
    } else {
        match &manifest.wasm {
            // A plugin under development may not be built yet: Flux builds it.
            Some(wasm) if files.read(wasm).is_none() && source != PluginSource::Dev => {
                Some(format!("The component {wasm} is missing"))
            }
            _ => None,
        }
    };
    PluginEntry {
        manifest,
        files,
        source,
        locales,
        problem,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::temp_dir;

    fn manifest(id: &str, name: &str, api: &str) -> String {
        format!(
            "id = \"{id}\"\nname = \"{name}\"\nversion = \"1.0.0\"\napi = \"{api}\"\nwasm = \
             \"plugin.wasm\"\n"
        )
    }

    /// A plugin folder in `parent`, with or without its component.
    fn folder(parent: &Path, id: &str, name: &str, wasm: bool) -> PathBuf {
        let dir = parent.join(id);
        std::fs::create_dir_all(dir.join("locales")).unwrap();
        std::fs::write(dir.join(MANIFEST), manifest(id, name, crate::API_VERSION)).unwrap();
        if wasm {
            std::fs::write(dir.join("plugin.wasm"), b"\0asm").unwrap();
        }
        std::fs::write(
            dir.join("locales/ru.toml"),
            format!("\"{name}\" = \"Плагин\"\n"),
        )
        .unwrap();
        dir
    }

    const BUNDLED_MANIFEST: &str = "id = \"flux.todo\"\nname = \"TODO\"\nversion = \"0.1.0\"\napi \
                                    = \"0.2\"\nwasm = \"todo.wasm\"\n";
    const BUNDLED: Bundled = Bundled {
        files: &[
            ("flux-plugin.toml", BUNDLED_MANIFEST.as_bytes()),
            ("todo.wasm", b"\0asm"),
            ("locales/ru.toml", "\"TODO\" = \"Задачи\"\n".as_bytes()),
            ("icons/todo.svg", b"<svg/>"),
        ],
    };

    #[test]
    fn finds_bundled_installed_and_dev_plugins() {
        let installed = temp_dir("installed");
        folder(&installed, "someone.zeta", "Zeta", true);
        folder(&installed, "someone.alpha", "Alpha", true);
        folder(&installed, "someone.broken", "Broken", false);
        std::fs::write(installed.join("someone.broken/flux-plugin.toml"), "id = 1").unwrap();
        let dev_parent = temp_dir("dev");
        let dev = folder(&dev_parent, "someone.alpha", "Alpha Dev", false);
        let scan = scan_dirs(&[BUNDLED], &installed, &[dev]);
        let names: Vec<&str> = scan
            .plugins
            .iter()
            .map(|p| p.manifest.name.as_str())
            .collect();
        // Bundled first, then by name; the dev folder overrides the installed copy.
        assert_eq!(names, ["TODO", "Alpha Dev", "Zeta"]);
        let alpha = &scan.plugins[1];
        assert_eq!(alpha.source, PluginSource::Dev);
        // A plugin under development may be unbuilt: Flux builds it.
        assert_eq!(alpha.problem, None);
        assert_eq!(alpha.translate("ru", "Alpha Dev"), "Плагин");
        assert_eq!(scan.errors.len(), 1);
        assert!(scan.errors[0].path.ends_with("someone.broken"));
    }

    #[test]
    fn bundled_files_and_translations() {
        let entry = load_bundled(&BUNDLED).unwrap();
        assert_eq!(entry.source, PluginSource::Bundled);
        assert_eq!(entry.wasm().as_deref(), Some(&b"\0asm"[..]));
        assert_eq!(entry.translate("ru", "TODO"), "Задачи");
        assert_eq!(entry.translate("en", "TODO"), "TODO");
        assert_eq!(entry.files.list("locales/"), ["locales/ru.toml"]);
        assert_eq!(entry.files.list("icons/"), ["icons/todo.svg"]);
        assert!(entry.files.dir().is_none());
    }

    #[test]
    fn what_keeps_a_plugin_from_running() {
        let parent = temp_dir("problems");
        let missing = folder(&parent, "someone.missing", "Missing", false);
        let entry = load_dir(&missing, PluginSource::Installed).unwrap();
        assert!(entry.problem.unwrap().contains("plugin.wasm"));
        let future = folder(&parent, "someone.future", "Future", true);
        std::fs::write(
            future.join(MANIFEST),
            manifest("someone.future", "Future", "2.0"),
        )
        .unwrap();
        let entry = load_dir(&future, PluginSource::Installed).unwrap();
        assert!(entry.problem.unwrap().contains("2.0"));
    }

    #[test]
    fn files_stay_inside_the_plugin() {
        let parent = temp_dir("inside");
        let dir = folder(&parent, "someone.inside", "Inside", true);
        std::fs::write(parent.join("secret.txt"), "secret").unwrap();
        let files = PluginFiles::Disk(dir);
        assert!(files.read("plugin.wasm").is_some());
        assert!(files.read("../secret.txt").is_none());
        assert!(files.read("/etc/hosts").is_none());
    }
}
