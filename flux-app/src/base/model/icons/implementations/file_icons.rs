//! The icons of files and folders, from the set in use or the plain ones.

use gpui::prelude::*;
use gpui::{Div, Hsla, div, px, svg};

use crate::base::model::icons::{FileIcon, ICON_SIZE, IconName, IconSource};
use crate::base::theme::UiColors;

/// An icon drawn from `source` as a mask in `color`, in a box of [`ICON_SIZE`].
pub fn source_icon(source: &IconSource, color: Hsla) -> Div {
    div()
        .flex_none()
        .size(px(ICON_SIZE))
        .child(svg().path(source.path()).size_full().text_color(color))
}

/// A file's icon by name: the chosen set of file icons first, then the icon of the file's
/// language (both from plugins, [`crate::base::icon_themes`]), then Flux's plain one.
pub fn file_icon(file_name: &str, ui: &UiColors) -> FileIcon {
    crate::base::icon_themes::resolve_file(file_name, ui)
        .unwrap_or_else(|| builtin_file_icon(file_name, ui))
}

/// Flux's plain icon of a file, when no set of file icons has one for it (the set is turned off, or
/// it doesn't know the file): the document glyph in the muted text color.
pub fn builtin_file_icon(file_name: &str, ui: &UiColors) -> FileIcon {
    let _ = file_name;
    FileIcon::builtin(IconName::File, ui.text_muted)
}

/// Flux's plain folder icon, open or closed.
pub fn builtin_folder_icon(expanded: bool, ui: &UiColors) -> FileIcon {
    FileIcon::builtin(
        if expanded {
            IconName::FolderOpen
        } else {
            IconName::Folder
        },
        ui.folder,
    )
}

/// Directory icon: open or closed — the chosen set's, otherwise Flux's plain one.
pub fn folder_icon(expanded: bool, ui: &UiColors) -> FileIcon {
    crate::base::icon_themes::resolve_folder(expanded, ui)
        .unwrap_or_else(|| builtin_folder_icon(expanded, ui))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::model::icons::{GEMINI_LOGO, PluginIcon, plugin_icon};
    use crate::base::theme::Theme;

    #[test]
    fn plugin_icons_by_name() {
        let ui = Theme::flux_night().ui;
        let resolve = |name: &str| plugin_icon("flux.todo", name, &ui);
        assert_eq!(
            resolve("refresh"),
            Some(PluginIcon::Builtin(IconName::Refresh))
        );
        assert_eq!(
            resolve("gemini"),
            Some(PluginIcon::Brand(GEMINI_LOGO.into()))
        );
        assert_eq!(
            resolve("file:main.rs"),
            Some(PluginIcon::File(file_icon("main.rs", &ui)))
        );
        assert_eq!(
            resolve("folder"),
            Some(PluginIcon::File(folder_icon(false, &ui)))
        );
        assert_eq!(
            resolve("icons/todo.svg"),
            Some(PluginIcon::Asset("plugins/flux.todo/icons/todo.svg".into()))
        );
        assert_eq!(
            resolve("todo.svg"),
            Some(PluginIcon::Asset("plugins/flux.todo/todo.svg".into()))
        );
        assert_eq!(resolve("no-such-icon"), None);
    }
}
