use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

use crate::model::icons::{Assets, IconName, PLUGIN_ASSETS, PLUGIN_FILES};

/// The Flux app tile: the white «Flow» mark over mountains on blue. A color SVG, drawn with
/// `img(icons::LOGO)`, not as a mask; the mark alone in one color is `IconName::Logo`.
pub const LOGO: &str = "brand/logo.svg";

/// Official full-color Google Gemini 2025 icon SVG.
pub const GEMINI_LOGO: &str = "brand/gemini.svg";

/// Color brand assets: path → contents.
const BRAND: &[(&str, &[u8])] = &[
    (
        LOGO,
        include_bytes!("../../../../../../flux-app/assets/brand/logo.svg"),
    ),
    (
        GEMINI_LOGO,
        include_bytes!("../../../../../../flux-app/assets/brand/gemini.svg"),
    ),
];

/// A file of a registered plugin by its asset path (`plugins/<id>/icons/todo.svg`).
fn plugin_file(path: &str) -> Option<Cow<'static, [u8]>> {
    let (plugin, relative) = path.strip_prefix(PLUGIN_ASSETS)?.split_once('/')?;
    let files = PLUGIN_FILES.lock().unwrap().get(plugin)?.clone();
    files.read(relative)
}

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        if path.starts_with(PLUGIN_ASSETS) {
            return Ok(plugin_file(path));
        }
        let brand = BRAND.iter().find(|(name, _)| *name == path);
        Ok(IconName::ALL
            .iter()
            .find(|icon| icon.path() == path)
            .map(|icon| icon.source())
            .or(brand.map(|(_, source)| *source))
            .map(Cow::Borrowed))
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(IconName::ALL
            .iter()
            .map(|icon| icon.path())
            .filter(|icon| icon.starts_with(path))
            .map(SharedString::from)
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assets_are_found_by_path() {
        let source = Assets.load(IconName::Search.path()).unwrap();
        assert!(source.is_some());
        let logo = Assets.load(LOGO).unwrap().unwrap();
        assert!(std::str::from_utf8(&logo).unwrap().contains("<svg"));
        assert!(Assets.load("icons/missing.svg").unwrap().is_none());
    }
}
