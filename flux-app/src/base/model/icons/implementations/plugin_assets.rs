//! The files of plugins served as assets, and the icons plugins name.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use flux_plugin::registry::PluginFiles;
use gpui::SharedString;

use crate::base::model::icons::{GEMINI_LOGO, IconName, PluginIcon, file_icon, folder_icon};
use crate::base::theme::UiColors;

/// The prefix of the asset paths of plugins' files.
pub(in crate::base::model::icons) const PLUGIN_ASSETS: &str = "plugins/";

/// The files of the plugins that may be drawn, by plugin id. gpui asks [`Assets`](crate::base::model::icons::structs::assets::Assets) for them from
/// any thread.
pub(in crate::base::model::icons) static PLUGIN_FILES: LazyLock<
    Mutex<HashMap<String, PluginFiles>>,
> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// The asset path of a file of a plugin (`icons/todo.svg`): `svg().path(…)` draws it once the
/// plugin's files are registered ([`register_plugin_files`]).
pub fn plugin_asset(plugin: &str, relative: &str) -> SharedString {
    format!("{PLUGIN_ASSETS}{plugin}/{relative}").into()
}

/// Makes a plugin's files available to [`Assets`](crate::base::model::icons::structs::assets::Assets) under [`plugin_asset`] paths.
pub fn register_plugin_files(plugin: &str, files: PluginFiles) {
    PLUGIN_FILES
        .lock()
        .unwrap()
        .insert(plugin.to_string(), files);
}

/// The folder a plugin is installed in (API 0.5: its pictures); `None` for a bundled one.
pub fn plugin_folder(plugin: &str) -> Option<std::path::PathBuf> {
    match PLUGIN_FILES.lock().unwrap().get(plugin)? {
        PluginFiles::Disk(dir) => Some(dir.clone()),
        PluginFiles::Embedded(_) => None,
    }
}

/// Forgets a plugin's files: it was turned off or removed.
pub fn unregister_plugin_files(plugin: &str) {
    PLUGIN_FILES.lock().unwrap().remove(plugin);
}

/// The icon `name` of the plugin `plugin`: "file:<name>" — a file type, a path with `/` or an
/// `.svg` — the plugin's file, otherwise a built-in icon by its file name; `None` if there is no
/// such built-in icon.
pub fn plugin_icon(plugin: &str, name: &str, ui: &UiColors) -> Option<PluginIcon> {
    if let Some(file) = name.strip_prefix("file:") {
        return Some(PluginIcon::File(file_icon(file, ui)));
    }
    if name.contains('/') || name.ends_with(".svg") {
        return Some(PluginIcon::Asset(plugin_asset(plugin, name)));
    }
    match name {
        "folder" => Some(PluginIcon::File(folder_icon(false, ui))),
        "folder-open" => Some(PluginIcon::File(folder_icon(true, ui))),
        "gemini" => Some(PluginIcon::Brand(GEMINI_LOGO.into())),
        _ => IconName::from_file_name(name).map(PluginIcon::Builtin),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::model::icons::Assets;
    use gpui::AssetSource;

    #[test]
    fn plugin_files_are_served_while_registered() {
        static FILES: &[(&str, &[u8])] = &[("icons/demo.svg", b"<svg/>")];
        let path = plugin_asset("test.assets", "icons/demo.svg");
        assert!(Assets.load(&path).unwrap().is_none());
        register_plugin_files("test.assets", PluginFiles::Embedded(FILES));
        assert_eq!(Assets.load(&path).unwrap().as_deref(), Some(&b"<svg/>"[..]));
        assert!(
            Assets
                .load(&plugin_asset("test.assets", "icons/missing.svg"))
                .unwrap()
                .is_none()
        );
        unregister_plugin_files("test.assets");
        assert!(Assets.load(&path).unwrap().is_none());
    }
}
