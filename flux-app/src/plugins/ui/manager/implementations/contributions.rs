use flux_plugin::manifest::{GrammarSourceSpec, InstallSpec, Manifest, MenuLocation};
use gpui::prelude::*;
use gpui::{AnyElement, Div, Keystroke, SharedString, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::UiColors;
use crate::i18n::{tr, trf, trn};
use crate::plugins::ui::manager::ContributionNames;
use crate::search::command_palette::keystroke_label;

/// What a plugin adds, from its manifest (the Contributions tab of the Installed and of the
/// Marketplace): commands, tool windows, context menus, status bar items, languages, language
/// servers, color themes, icon sets; then `problems` — what of them couldn't be read. Theme and
/// icon set names come from their files: `themes` and `icon_themes` when known, else the files.
pub(crate) fn contribution_sections(
    manifest: &Manifest,
    translate: &dyn Fn(&str) -> String,
    names: ContributionNames,
    ui: UiColors,
) -> Vec<AnyElement> {
    let mut sections: Vec<AnyElement> = Vec::new();
    if !manifest.commands.is_empty() {
        let category =
            |category: &Option<String>| translate(category.as_deref().unwrap_or(&manifest.name));
        let rows = manifest.commands.iter().map(|command| {
            contribution_row(
                IconName::Command,
                format!(
                    "{}: {}",
                    category(&command.category),
                    translate(&command.title)
                ),
                command.keys.as_deref(),
                ui,
            )
        });
        sections.push(contribution_section(tr("Commands"), rows, ui));
    }
    if !manifest.tool_windows.is_empty() {
        let rows = manifest.tool_windows.iter().map(|window| {
            contribution_row(
                IconName::Sidebar,
                translate(&window.title),
                window.keys.as_deref(),
                ui,
            )
        });
        sections.push(contribution_section(tr("Tool Windows"), rows, ui));
    }
    if !manifest.menus.is_empty() {
        let rows = manifest.menus.iter().filter_map(|menu| {
            let command = manifest.command(&menu.command)?;
            let title = translate(&command.title);
            let text = match menu.location {
                MenuLocation::Editor => trf("Editor menu: {0}", &[&title]),
                MenuLocation::Tree => trf("Project tree menu: {0}", &[&title]),
                MenuLocation::Tab => trf("Tab menu: {0}", &[&title]),
            };
            Some(contribution_row(IconName::More, text, None, ui))
        });
        sections.push(contribution_section(tr("Context Menus"), rows, ui));
    }
    if !manifest.status_items.is_empty() {
        let count = manifest.status_items.len();
        sections.push(contribution_section(
            tr("Status Bar"),
            std::iter::once(contribution_row(
                IconName::Info,
                trn(count, "{n} item", "{n} items"),
                None,
                ui,
            )),
            ui,
        ));
    }
    if !manifest.languages.is_empty() {
        let rows = manifest.languages.iter().map(|language| {
            let mut files: Vec<String> = language
                .extensions
                .iter()
                .map(|extension| format!(".{extension}"))
                .collect();
            files.extend(language.file_names.iter().cloned());
            files.extend(language.file_patterns.iter().cloned());
            let grammar = match manifest
                .grammar(&language.grammar)
                .map(|grammar| &grammar.source)
            {
                Some(GrammarSourceSpec::Builtin(_)) => tr("grammar built into Flux"),
                Some(GrammarSourceSpec::Wasm { .. }) => tr("WebAssembly grammar"),
                None => "",
            };
            let mut text = translate(&language.name);
            if !files.is_empty() {
                text = format!("{text} · {}", files.join(", "));
            }
            if !grammar.is_empty() {
                text = format!("{text} · {grammar}");
            }
            contribution_row(IconName::File, text, None, ui)
        });
        sections.push(contribution_section(tr("Languages"), rows, ui));
    }
    if !manifest.language_servers.is_empty() {
        let rows = manifest.language_servers.iter().map(|server| {
            let how = match &server.install {
                None => tr("uses the one on this Mac").to_string(),
                Some(install) => install_label(install),
            };
            contribution_row(
                IconName::Command,
                format!("{} · {how}", server.id),
                None,
                ui,
            )
        });
        sections.push(contribution_section(tr("Language Servers"), rows, ui));
    }
    if !manifest.themes.is_empty() {
        let rows: Vec<Div> = if names.themes.is_empty() {
            manifest
                .themes
                .iter()
                .map(|theme| contribution_row(IconName::Palette, theme.file.clone(), None, ui))
                .collect()
        } else {
            names
                .themes
                .iter()
                .map(|(name, appearance)| {
                    let appearance = if appearance == "light" {
                        tr("Light")
                    } else {
                        tr("Dark")
                    };
                    contribution_row(
                        IconName::Palette,
                        format!("{name} · {appearance}"),
                        None,
                        ui,
                    )
                })
                .collect()
        };
        sections.push(contribution_section(tr("Color Themes"), rows, ui));
    }
    if !manifest.icon_themes.is_empty() {
        let rows: Vec<Div> = if names.icon_themes.is_empty() {
            manifest
                .icon_themes
                .iter()
                .map(|icons| contribution_row(IconName::Folder, icons.file.clone(), None, ui))
                .collect()
        } else {
            names
                .icon_themes
                .iter()
                .map(|name| contribution_row(IconName::Folder, name.clone(), None, ui))
                .collect()
        };
        sections.push(contribution_section(tr("Icon Sets"), rows, ui));
    }
    if !names.problems.is_empty() {
        let rows = names.problems.into_iter().map(|problem| {
            div()
                .flex()
                .items_start()
                .gap_2p5()
                .px_2()
                .py_1()
                .rounded(px(ui::RADIUS_SM))
                .child(
                    div()
                        .pt(px(2.))
                        .child(icon(IconName::Error, ui.error).size(px(13.))),
                )
                .child(div().flex_1().min_w_0().text_color(ui.error).child(problem))
        });
        sections.push(contribution_section(tr("Problems"), rows, ui));
    }
    sections
}

/// The sections of the Contributions tab, or a word that there are none.
pub(crate) fn contributions_list(sections: Vec<AnyElement>, ui: UiColors) -> Div {
    if sections.is_empty() {
        return div()
            .text_color(ui.dim)
            .child(tr("The plugin adds nothing to the window."));
    }
    div().flex().flex_col().gap_4().children(sections)
}

/// How Flux installs a language server, in a few words.
fn install_label(install: &InstallSpec) -> String {
    match install {
        InstallSpec::Npm { packages, .. } => trf("installs with npm: {0}", &[&packages.join(", ")]),
        InstallSpec::GitHub { repo, .. } => trf("installs from GitHub: {0}", &[repo]),
        InstallSpec::Go { package, .. } => trf("installs with go install: {0}", &[package]),
        InstallSpec::Rustup { component, .. } => trf("installs with rustup: {0}", &[component]),
    }
}

/// A group of the Contributions tab: a label over its rows.
pub(in crate::plugins::ui::manager) fn contribution_section(
    label: &'static str,
    rows: impl IntoIterator<Item = Div>,
    ui: UiColors,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().pb_0p5().child(ui::section_label(label, ui)))
        .children(rows)
        .into_any_element()
}

/// A row of the Contributions tab: what it is, and its default shortcut.
pub(in crate::plugins::ui::manager) fn contribution_row(
    name: IconName,
    text: impl Into<SharedString>,
    keys: Option<&str>,
    ui: UiColors,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2p5()
        .px_2()
        .py_1()
        .rounded(px(ui::RADIUS_SM))
        .child(icon(name, ui.dim).size(px(13.)))
        .child(div().flex_1().min_w_0().truncate().child(text.into()))
        .children(keys.and_then(keys_label).map(|label| ui::keys(&label, ui)))
}

/// A shortcut of a manifest in gpui's notation ("alt-cmd-shift-t", "cmd-k cmd-s") as the
/// palette shows it ("⌥⇧⌘T", "⌘K ⌘S"; in the system's keys, `keymap::system_keys`); none when it
/// doesn't parse.
fn keys_label(keys: &str) -> Option<String> {
    crate::base::keymap::system_keys(keys)
        .split_whitespace()
        .map(|part| {
            Keystroke::parse(part)
                .ok()
                .map(|keystroke| keystroke_label(&keystroke.modifiers, &keystroke.key))
        })
        .collect::<Option<Vec<_>>>()
        .filter(|parts| !parts.is_empty())
        .map(|parts| parts.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_read_as_the_palette_shows_them() {
        // The system's keys: a manifest names macOS keys.
        let on = |mac, windows| match crate::base::keymap::KeyOs::current() {
            crate::base::keymap::KeyOs::Mac => Some(mac),
            crate::base::keymap::KeyOs::Windows => Some(windows),
        };
        assert_eq!(
            keys_label("alt-cmd-shift-t").as_deref(),
            on("⌥⇧⌘T", "Ctrl+Alt+Shift+T")
        );
        assert_eq!(
            keys_label("cmd-k cmd-s").as_deref(),
            on("⌘K ⌘S", "Ctrl+K Ctrl+S")
        );
        assert_eq!(keys_label(""), None);
    }
}
