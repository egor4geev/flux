use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{LazyLock, Mutex};

use flux_plugin::catalog::IndexEntry;
use flux_plugin::registry::PluginFiles;
use gpui::prelude::*;
use gpui::{AnyElement, Hsla, SharedString, px, svg};

use crate::base::icons::{self, IconName, icon};

// --- Icons of the index ---

/// The asset paths of the icons of the index, by plugin, with the hash of their SVG.
static ICONS: LazyLock<Mutex<HashMap<String, (u64, SharedString)>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// The plugin's icon from the index (its SVG, before it is installed), as an asset path. The SVG
/// is served from memory; a changed icon gets a new path (gpui keeps drawn SVGs by path).
pub fn index_icon(entry: &IndexEntry) -> Option<SharedString> {
    let svg = entry.icon_svg.as_ref()?;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    svg.hash(&mut hasher);
    let hash = hasher.finish();
    let mut known = ICONS.lock().unwrap();
    if let Some((known_hash, path)) = known.get(&entry.id)
        && *known_hash == hash
    {
        return Some(path.clone());
    }
    let key = format!("catalog:{}", entry.id);
    let file: &'static str = Box::leak(format!("icon-{hash:x}.svg").into_boxed_str());
    let bytes: &'static [u8] = Box::leak(svg.clone().into_bytes().into_boxed_slice());
    let files: &'static [(&'static str, &'static [u8])] =
        Box::leak(vec![(file, bytes)].into_boxed_slice());
    icons::register_plugin_files(&key, PluginFiles::Embedded(files));
    let path = icons::plugin_asset(&key, file);
    known.insert(entry.id.clone(), (hash, path.clone()));
    Some(path)
}

/// The plugin's icon of the index in `color`, or a puzzle piece.
pub fn entry_icon(entry: &IndexEntry, size: f32, color: Hsla) -> AnyElement {
    match index_icon(entry) {
        Some(path) => svg()
            .path(path)
            .flex_none()
            .size(px(size))
            .text_color(color)
            .into_any_element(),
        None => icon(IconName::Puzzle, color)
            .flex_none()
            .size(px(size))
            .into_any_element(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_of_the_index_are_served_from_memory() {
        let mut entry = IndexEntry {
            id: "test.icon".into(),
            name: "Icon".into(),
            version: "1.0.0".into(),
            api: flux_plugin::API_VERSION.into(),
            description: String::new(),
            authors: Vec::new(),
            repository: None,
            categories: Vec::new(),
            manifest: String::new(),
            download: String::new(),
            sha256: String::new(),
            size: 0,
            icon_svg: Some("<svg viewBox=\"0 0 16 16\"/>".into()),
            readme: None,
            languages: Vec::new(),
            themes: Vec::new(),
            icon_themes: Vec::new(),
            updated: None,
            locales: Default::default(),
        };
        use gpui::AssetSource;
        let path = index_icon(&entry).unwrap();
        assert_eq!(
            index_icon(&entry).unwrap(),
            path,
            "the same SVG keeps its path"
        );
        let served = icons::Assets.load(&path).unwrap().unwrap();
        assert_eq!(&*served, b"<svg viewBox=\"0 0 16 16\"/>");
        entry.icon_svg = Some("<svg viewBox=\"0 0 16 16\"><path/></svg>".into());
        assert_ne!(
            index_icon(&entry).unwrap(),
            path,
            "a changed icon gets a new path"
        );
        entry.icon_svg = None;
        assert!(index_icon(&entry).is_none());
    }
}
