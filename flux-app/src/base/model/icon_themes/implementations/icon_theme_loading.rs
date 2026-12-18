//! Reading the sets of file icons out of plugins, and the languages' own icons.

use std::sync::Arc;

use flux_plugin::registry::PluginEntry;
use gpui::{App, Hsla, SharedString, rgba};

use crate::base::icons::{self, IconSource};
use crate::base::model::icon_themes::{
    ColorRef, Defaults, Entry, IconTheme, LanguageIcon, Rules, STATE, apply,
};
use crate::base::theme::UiColors;

/// Reads the icon sets of `plugins` (the turned-on ones) and the icons of their languages, and
/// puts the chosen set in use. Returns the problems found (plugin id, what).
pub fn load_plugin_icons(plugins: &[Arc<PluginEntry>], cx: &mut App) -> Vec<(String, String)> {
    let mut themes = Vec::new();
    let mut languages = Rules::default();
    let mut problems = Vec::new();
    for entry in plugins {
        let manifest = &entry.manifest;
        let has_icons = !manifest.icon_themes.is_empty()
            || manifest
                .languages
                .iter()
                .any(|language| language.icon.is_some());
        if !has_icons {
            continue;
        }
        let plugin = SharedString::from(entry.id().to_string());
        // The SVGs are drawn as the plugin's assets; the store registers them too, but only once
        // the window has found the plugins — the first frame must already have them.
        icons::register_plugin_files(entry.id(), entry.files.clone());
        for spec in &manifest.icon_themes {
            let text = entry
                .files
                .read(&spec.file)
                .and_then(|bytes| String::from_utf8(bytes.into_owned()).ok());
            let Some(text) = text else {
                problems.push((plugin.to_string(), format!("{} is missing", spec.file)));
                continue;
            };
            match parse_icon_theme(&plugin, &text) {
                Ok(mut theme) => {
                    let missing = theme.drop_missing(|path| entry.files.read(path).is_some());
                    if !missing.is_empty() {
                        problems.push((
                            plugin.to_string(),
                            format!("{}: missing icons: {}", spec.file, missing.join(", ")),
                        ));
                    }
                    themes.push(Arc::new(theme));
                }
                Err(err) => problems.push((plugin.to_string(), format!("{}: {err}", spec.file))),
            }
        }
        for language in &manifest.languages {
            let Some(icon) = &language.icon else {
                continue;
            };
            if entry.files.read(icon).is_none() {
                problems.push((
                    plugin.to_string(),
                    format!("language {}: {icon} is missing", language.id),
                ));
                continue;
            }
            let color = match language.icon_color.as_deref() {
                None => ColorRef::Token(|ui| ui.text_muted),
                Some(color) => match parse_color(color) {
                    Ok(color) => color,
                    Err(err) => {
                        problems.push((
                            plugin.to_string(),
                            format!("language {}: icon-color: {err}", language.id),
                        ));
                        ColorRef::Token(|ui| ui.text_muted)
                    }
                },
            };
            let entry = Entry {
                source: IconSource::Asset(icons::plugin_asset(&plugin, icon)),
                color: Some(color),
                tint: None,
            };
            add_language_icon(
                &mut languages,
                &LanguageIcon {
                    plugin: plugin.clone(),
                    extensions: language.extensions.clone(),
                    file_names: language.file_names.clone(),
                    file_patterns: language.file_patterns.clone(),
                    icon: icon.clone(),
                    color: language.icon_color.clone(),
                },
                entry,
            );
        }
    }
    {
        let mut state = STATE.write().unwrap();
        state.themes = themes;
        state.languages = languages;
    }
    apply(cx);
    problems
}

/// A language plugin's icon for its files: later plugins win, as their languages do.
pub(in crate::base::model::icon_themes) fn add_language_icon(
    rules: &mut Rules,
    language: &LanguageIcon,
    entry: Entry,
) {
    for name in &language.file_names {
        rules
            .file_names
            .insert(name.to_ascii_lowercase(), entry.clone());
    }
    for extension in &language.extensions {
        let extension = extension.to_ascii_lowercase();
        rules.extension_dots = rules.extension_dots.max(extension.matches('.').count());
        rules.extensions.insert(extension, entry.clone());
    }
    for pattern in &language.file_patterns {
        let pattern = pattern.to_ascii_lowercase();
        rules.patterns.retain(|(known, _)| *known != pattern);
        rules.patterns.push((pattern, entry.clone()));
    }
}

/// Reads an icon set's file (`docs/icon-themes.md`) of the plugin `plugin`: its SVGs become that
/// plugin's assets.
pub fn parse_icon_theme(plugin: &str, text: &str) -> Result<IconTheme, String> {
    let table: toml::Table = text
        .parse()
        .map_err(|err: toml::de::Error| err.message().to_string())?;
    let mut name = None;
    let mut defaults = Defaults::default();
    let mut rules = Rules::default();
    for (key, value) in &table {
        match key.as_str() {
            "name" => match value.as_str() {
                Some(text) if !text.trim().is_empty() => name = Some(text.trim().to_string()),
                _ => return Err("name: a non-empty string".into()),
            },
            "defaults" => {
                let section = value
                    .as_table()
                    .ok_or("defaults: a table of file, folder, folder-open")?;
                for (kind, value) in section {
                    let entry = parse_entry(plugin, &format!("defaults.{kind}"), value)?;
                    match kind.as_str() {
                        "file" => defaults.file = Some(entry),
                        "folder" => defaults.folder = Some(entry),
                        "folder-open" => defaults.folder_open = Some(entry),
                        other => {
                            return Err(format!(
                                "defaults.{other}: unknown (file, folder, folder-open)"
                            ));
                        }
                    }
                }
            }
            "file-names" | "name-prefixes" | "extensions" => {
                let section = value
                    .as_table()
                    .ok_or_else(|| format!("{key}: a table of names and icons"))?;
                for (name, value) in section {
                    let path = format!("{key}.\"{name}\"");
                    let lower = name.to_ascii_lowercase();
                    if lower.is_empty() {
                        return Err(format!("{path}: an empty name"));
                    }
                    let entry = parse_entry(plugin, &path, value)?;
                    match key.as_str() {
                        "file-names" => {
                            rules.file_names.insert(lower, entry);
                        }
                        "name-prefixes" => rules.prefixes.push((lower, entry)),
                        _ => {
                            if lower.starts_with('.') {
                                return Err(format!(
                                    "{path}: extensions go without the leading dot"
                                ));
                            }
                            rules.extension_dots =
                                rules.extension_dots.max(lower.matches('.').count());
                            rules.extensions.insert(lower, entry);
                        }
                    }
                }
            }
            other => {
                return Err(format!(
                    "{other}: unknown key (name, defaults, file-names, name-prefixes, extensions)"
                ));
            }
        }
    }
    rules
        .prefixes
        .sort_by(|(a, _), (b, _)| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    let name = name.ok_or("name is missing")?;
    if rules.is_empty()
        && defaults.file.is_none()
        && defaults.folder.is_none()
        && defaults.folder_open.is_none()
    {
        return Err("no icons".into());
    }
    Ok(IconTheme {
        name: name.into(),
        plugin: plugin.to_string().into(),
        defaults,
        rules,
    })
}

/// `{ icon = "icons/rust.svg", color = "orange" }`; without a color — a full-color SVG, whose
/// optional `tint` is the color of what goes with the file.
fn parse_entry(plugin: &str, path: &str, value: &toml::Value) -> Result<Entry, String> {
    let table = value
        .as_table()
        .ok_or_else(|| format!("{path}: {{ icon = \"icons/….svg\", color = \"…\" }}"))?;
    let mut icon = None;
    let mut color = None;
    let mut tint = None;
    for (key, value) in table {
        let text = || {
            value
                .as_str()
                .ok_or_else(|| format!("{path}.{key}: a string"))
        };
        match key.as_str() {
            "icon" => icon = Some(text()?.to_string()),
            "color" => {
                color = Some(parse_color(text()?).map_err(|err| format!("{path}.color: {err}"))?)
            }
            "tint" => {
                tint = Some(parse_color(text()?).map_err(|err| format!("{path}.tint: {err}"))?)
            }
            other => return Err(format!("{path}.{other}: unknown (icon, color, tint)")),
        }
    }
    let icon = icon.ok_or_else(|| format!("{path}: no icon"))?;
    let fine = icon.ends_with(".svg")
        && !icon.starts_with('/')
        && !icon.contains('\\')
        && icon.split('/').all(|part| !part.is_empty() && part != "..");
    if !fine {
        return Err(format!(
            "{path}.icon: \"{icon}\" — an SVG in the plugin's folder, like \"icons/rust.svg\""
        ));
    }
    if color.is_some() && tint.is_some() {
        return Err(format!(
            "{path}: `tint` is for full-color icons (without `color`)"
        ));
    }
    Ok(Entry {
        source: IconSource::Asset(icons::plugin_asset(plugin, &icon)),
        color,
        tint,
    })
}

/// A shade of the theme's palette by name (`orange`, `text-muted`), or `#rrggbb` / `#rrggbbaa`.
fn parse_color(text: &str) -> Result<ColorRef, String> {
    if let Some(hex) = text.strip_prefix('#') {
        let value = u32::from_str_radix(hex, 16).ok();
        return match (hex.len(), value) {
            (6, Some(value)) => Ok(ColorRef::Fixed(rgba((value << 8) | 0xff).into())),
            (8, Some(value)) => Ok(ColorRef::Fixed(rgba(value).into())),
            _ => Err(format!("\"{text}\" — #rrggbb or #rrggbbaa")),
        };
    }
    let token: fn(&UiColors) -> Hsla = match text.replace('_', "-").as_str() {
        "foreground" => |ui| ui.foreground,
        "text-muted" => |ui| ui.text_muted,
        "dim" => |ui| ui.dim,
        "text-disabled" => |ui| ui.text_disabled,
        "accent" => |ui| ui.accent,
        "accent-text" => |ui| ui.accent_text,
        "success" => |ui| ui.success,
        "warning" => |ui| ui.warning,
        "error" => |ui| ui.error,
        "info" => |ui| ui.info,
        "modified" => |ui| ui.modified,
        "blue" => |ui| ui.blue,
        "indigo" => |ui| ui.indigo,
        "violet" => |ui| ui.violet,
        "pink" => |ui| ui.pink,
        "red" => |ui| ui.red,
        "orange" => |ui| ui.orange,
        "amber" => |ui| ui.amber,
        "lime" => |ui| ui.lime,
        "green" => |ui| ui.green,
        "teal" => |ui| ui.teal,
        "cyan" => |ui| ui.cyan,
        "folder" => |ui| ui.folder,
        _ => {
            return Err(format!(
                "\"{text}\" — a palette shade (blue, indigo, violet, pink, red, orange, amber, \
                 lime, green, teal, cyan, folder, text-muted, dim, foreground, accent…) or #rrggbb"
            ));
        }
    };
    Ok(ColorRef::Token(token))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn mistakes_name_the_key() {
        let error = |text: &str| parse_icon_theme("test.set", text).unwrap_err();
        assert!(error("[extensions]\nrs = { icon = \"icons/rust.svg\" }").contains("name"));
        assert!(
            error(
                "name = \"T\"\n[extensions]\nrs = { icon = \"icons/rust.svg\", color = \"oranje\" }"
            )
            .contains("extensions.\"rs\".color")
        );
        assert!(
            error("name = \"T\"\n[extensions]\nrs = { icon = \"../rust.svg\", color = \"red\" }")
                .contains("extensions.\"rs\".icon")
        );
        assert!(
            error(
                "name = \"T\"\n[extensions]\nrs = { icon = \"icons/rust.png\", color = \"red\" }"
            )
            .contains("SVG")
        );
        assert!(
            error("name = \"T\"\n[extensions]\nrs = { icon = \"icons/rust.svg\", size = 3 }")
                .contains("extensions.\"rs\".size")
        );
        assert!(
            error("name = \"T\"\n[extensions]\n\".rs\" = { icon = \"icons/rust.svg\" }")
                .contains("dot")
        );
        assert!(
            error("name = \"T\"\n[folders]\nsrc = { icon = \"icons/src.svg\" }")
                .contains("folders")
        );
        assert!(
            error("name = \"T\"\n[defaults]\ndir = { icon = \"icons/d.svg\" }")
                .contains("defaults.dir")
        );
        assert!(
            error("name = \"T\"\n[extensions]\nrs = { icon = \"icons/r.svg\", color = \"red\", tint = \"red\" }")
                .contains("tint")
        );
        assert!(error("name = \"T\"").contains("no icons"));
        assert!(error("name = ").contains("string") || !error("name = ").is_empty());
    }
}
