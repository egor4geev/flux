//! Icons: monochrome 16×16 SVGs embedded in the binary. gpui draws an SVG as a mask, so the element
//! sets the color (`text_color`) and one file works in any color. A file's icon and its color are
//! chosen by name ([`file_icon`]), a directory's by [`folder_icon`]: from the set of file icons in
//! use (since stage 8.3 they are plugins; Flux's own set is the bundled `flux.icons`), otherwise the
//! plain file and folder icons.
//!
//! Plugins (stage 8) name their icons in views and manifests ([`plugin_icon`]): a built-in icon by
//! its file name, a file type by a file name, or an SVG of their own folder, served by [`Assets`]
//! under `plugins/<id>/…` once the plugin's files are registered ([`register_plugin_files`]).
//!
//! Stage 8.3: a file's icon comes from the chosen set of file icons — a plugin's
//! ([`crate::base::icon_themes`]), then from the language plugin of the file's type; an icon of a plugin
//! is one of its SVGs ([`IconSource::Asset`]), drawn as a mask in the set's color or, for a
//! full-color set, in its own colors ([`FileIcon::multicolor`]).

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use flux_plugin::registry::PluginFiles;
use gpui::{AssetSource, Div, Hsla, SharedString, Svg, div, img, prelude::*, px, svg};

use crate::base::theme::UiColors;

/// List of icons: variant name → file `assets/icons/<file>.svg`.
macro_rules! icons {
    ($($name:ident => $file:literal),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum IconName {
            $($name),*
        }

        impl IconName {
            pub const ALL: &[IconName] = &[$(IconName::$name),*];

            /// The path gpui uses to request an icon from [`Assets`].
            pub fn path(self) -> &'static str {
                match self {
                    $(IconName::$name => concat!("icons/", $file, ".svg")),*
                }
            }

            /// The icon whose file is `icons/<name>.svg` ("refresh", "file-plus").
            pub fn from_file_name(name: &str) -> Option<IconName> {
                match name {
                    $($file => Some(IconName::$name),)*
                    _ => None,
                }
            }

            fn source(self) -> &'static [u8] {
                match self {
                    $(IconName::$name => include_bytes!(concat!("../../../assets/icons/", $file, ".svg"))),*
                }
            }
        }
    };
}

icons! {
    // Interface
    Archive => "archive",
    ArrowDown => "arrow-down",
    ArrowLeft => "arrow-left",
    ArrowRight => "arrow-right",
    ArrowUp => "arrow-up",
    ArrowUpRight => "arrow-up-right",
    Bell => "bell",
    Board => "board",
    Bolt => "bolt",
    Bulb => "bulb",
    Branch => "branch",
    At => "at",
    Agent => "agent",
    Agents => "agents",
    Check => "check",
    CheckAll => "check-all",
    CheckCircle => "check-circle",
    Checklist => "checklist",
    ChatGpt => "chatgpt",
    Claude => "claude",
    CaseSensitive => "case-sensitive",
    Chat => "chat",
    ChevronDown => "chevron-down",
    ChevronLeft => "chevron-left",
    ChevronRight => "chevron-right",
    ChevronUp => "chevron-up",
    Clock => "clock",
    Close => "close",
    CollapseAll => "collapse-all",
    Command => "command",
    Commit => "commit",
    Copy => "copy",
    CornerDownRight => "corner-down-right",
    Diff => "diff",
    Dot => "dot",
    Download => "download",
    Error => "error",
    ExpandAll => "expand-all",
    Eye => "eye",
    File => "file",
    FilePlus => "file-plus",
    Filter => "filter",
    FindInFiles => "find-in-files",
    Flows => "flows",
    Forward => "forward",
    Fit => "fit",
    Folder => "folder",
    FolderOpen => "folder-open",
    FolderPlus => "folder-plus",
    Gauge => "gauge",
    Gemini => "gemini",
    GitLog => "git-log",
    Globe => "globe",
    Hash => "hash",
    Hidden => "hidden",
    History => "history",
    Info => "info",
    Keyboard => "keyboard",
    LayoutEditor => "layout-editor",
    LayoutPreview => "layout-preview",
    LayoutSplit => "layout-split",
    Logo => "logo",
    Menu => "menu",
    Merge => "merge",
    Minus => "minus",
    Moon => "moon",
    More => "more",
    Paperclip => "paperclip",
    Palette => "palette",
    Pencil => "pencil",
    Phone => "phone",
    Plan => "plan",
    Play => "play",
    Plug => "plug",
    Plus => "plus",
    Project => "project",
    Pull => "pull",
    Push => "push",
    Puzzle => "puzzle",
    Question => "question",
    Refresh => "refresh",
    Regex => "regex",
    Replace => "replace",
    ReplaceAll => "replace-all",
    Rollback => "rollback",
    Search => "search",
    Send => "send",
    Settings => "settings",
    Shield => "shield",
    Sidebar => "sidebar",
    SkipBack => "skip-back",
    SkipForward => "skip-forward",
    Slash => "slash",
    Smile => "smile",
    Sparkle => "sparkle",
    SplitDown => "split-down",
    SplitRight => "split-right",
    Star => "star",
    StarFilled => "star-filled",
    Stash => "stash",
    Stop => "stop",
    Sun => "sun",
    Tag => "tag",
    Terminal => "terminal",
    Transcribe => "transcribe",
    Trash => "trash",
    Unified => "unified",
    Update => "update",
    Volume => "volume",
    VolumeOff => "volume-off",
    Warning => "warning",
    WholeWord => "whole-word",
    // The window buttons of the title bar on Windows (part 10.9): Windows' 10 × 10 glyphs, 1 px
    // lines, in the middle of the grid.
    WindowClose => "window-close",
    WindowMaximize => "window-maximize",
    WindowMinimize => "window-minimize",
    WindowRestore => "window-restore",
}

/// Default icon size, to fit a list row and 13 px text.
pub const ICON_SIZE: f32 = 16.;

/// An icon of size [`ICON_SIZE`] in color `color`. The color is required: gpui paints an SVG only
/// with the element's own color, which is not inherited from the parent (without a color the icon
/// is invisible). To change the color when the parent is hovered, use `group_hover` on the icon
/// itself.
pub fn icon(name: IconName, color: Hsla) -> Svg {
    svg()
        .path(name.path())
        .flex_none()
        .size(px(ICON_SIZE))
        .text_color(color)
}

/// Maps an [`flux_agent::AgentIcon`] to Flux's monochrome SVG mask glyph.
pub fn agent_icon_name(icon: &flux_agent::AgentIcon) -> IconName {
    match icon {
        flux_agent::AgentIcon::Claude => IconName::Claude,
        flux_agent::AgentIcon::ChatGpt => IconName::ChatGpt,
        flux_agent::AgentIcon::Gemini => IconName::Gemini,
        flux_agent::AgentIcon::Custom(name) => {
            IconName::from_file_name(name).unwrap_or(IconName::Agents)
        }
    }
}

/// Returns an agent's brand color in the active theme.
///
/// ChatGPT's mark is monochrome and follows the theme's text color (light on dark themes, dark on
/// light themes); Claude uses the theme's tuned `ui.claude` token; other agents use their RGB hex
/// `brand_color`.
pub fn agent_brand_color(descriptor: &flux_agent::AgentDescriptor, ui: UiColors) -> Hsla {
    match descriptor.icon {
        flux_agent::AgentIcon::ChatGpt => ui.foreground,
        flux_agent::AgentIcon::Claude => ui.claude,
        _ => gpui::rgb(descriptor.brand_color).into(),
    }
}

/// Renders an agent's SVG glyph in `color` at `size` px.
pub fn agent_icon(descriptor: &flux_agent::AgentDescriptor, color: Hsla, size: f32) -> Svg {
    icon(agent_icon_name(&descriptor.icon), color).size(px(size))
}

/// Renders an icon at `size` px: official full-color brand SVG for Gemini, monochrome SVG mask
/// tinted with `color` otherwise.
pub fn glyph(name: IconName, color: Hsla, size: f32) -> gpui::AnyElement {
    if name == IconName::Gemini {
        return img(GEMINI_LOGO)
            .flex_none()
            .size(px(size))
            .into_any_element();
    }
    icon(name, color).size(px(size)).into_any_element()
}

/// Renders an agent's SVG glyph in its brand appearance at `size` px.
///
/// Gemini uses the official full-color 2025 brand SVG (`brand/gemini.svg`); ChatGPT uses its
/// monochrome mask in the active theme's text color; other agents use their monochrome mask glyph
/// tinted with [`agent_brand_color`].
pub fn agent_brand_icon(
    descriptor: &flux_agent::AgentDescriptor,
    size: f32,
    ui: UiColors,
) -> gpui::AnyElement {
    if matches!(descriptor.icon, flux_agent::AgentIcon::Gemini) {
        return img(GEMINI_LOGO)
            .flex_none()
            .size(px(size))
            .into_any_element();
    }
    agent_icon(descriptor, agent_brand_color(descriptor, ui), size).into_any_element()
}

/// Renders an agent's tinted icon tile (used in Settings, Welcome cards, and chat avatars).
pub fn agent_avatar_tile(
    descriptor: &flux_agent::AgentDescriptor,
    tile_size: f32,
    glyph_size: f32,
    radius: f32,
    ui: UiColors,
) -> Div {
    let brand = agent_brand_color(descriptor, ui);
    let (bg_alpha, border_alpha) = if matches!(descriptor.icon, flux_agent::AgentIcon::ChatGpt) {
        (0.10, 0.22)
    } else {
        (0.16, 0.32)
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(tile_size))
        .rounded(px(radius))
        .bg(brand.opacity(bg_alpha))
        .border_1()
        .border_color(brand.opacity(border_alpha))
        .child(agent_brand_icon(descriptor, glyph_size, ui))
}

/// What an icon is drawn from: one of Flux's own, or an SVG of a plugin (an asset path,
/// [`plugin_asset`]).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum IconSource {
    Builtin(IconName),
    Asset(SharedString),
}

impl IconSource {
    /// The path gpui asks [`Assets`] for.
    pub fn path(&self) -> SharedString {
        match self {
            IconSource::Builtin(name) => name.path().into(),
            IconSource::Asset(path) => path.clone(),
        }
    }
}

/// Icon and color for a file or directory.
#[derive(Clone, Debug, PartialEq)]
pub struct FileIcon {
    pub source: IconSource,
    /// The color of the file type: the icon's (unless it is multicolor), and the tints that go with
    /// the file (a tab's badge).
    pub color: Hsla,
    /// The SVG has colors of its own (a full-color set of icons): drawn as an image, not as a mask.
    pub multicolor: bool,
}

impl FileIcon {
    /// One of Flux's icons in `color`.
    pub fn builtin(name: IconName, color: Hsla) -> Self {
        Self {
            source: IconSource::Builtin(name),
            color,
            multicolor: false,
        }
    }

    /// A box of [`ICON_SIZE`] with the icon filling it: `size` and margins of the box apply. A
    /// full-color icon takes the alpha of [`FileIcon::color`] as its opacity: a list mutes an icon
    /// (an excluded file) by tinting its color.
    pub fn render(&self) -> Div {
        let path = self.source.path();
        let inner = if self.multicolor {
            img(path)
                .size_full()
                .opacity(self.color.a)
                .into_any_element()
        } else {
            svg()
                .path(path)
                .size_full()
                .text_color(self.color)
                .into_any_element()
        };
        div().flex_none().size(px(ICON_SIZE)).child(inner)
    }
}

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

/// The flux logo is a color SVG (facets and gradients); it is drawn with `img(icons::LOGO)`, not as
/// a mask.
pub const LOGO: &str = "brand/logo.svg";
/// Official full-color Google Gemini 2025 icon SVG.
pub const GEMINI_LOGO: &str = "brand/gemini.svg";

/// Color brand assets: path → contents.
const BRAND: &[(&str, &[u8])] = &[
    (LOGO, include_bytes!("../../../assets/brand/logo.svg")),
    (
        GEMINI_LOGO,
        include_bytes!("../../../assets/brand/gemini.svg"),
    ),
];

/// App assets for gpui: icons `icons/<name>.svg` and branding `brand/…`.
pub struct Assets;

/// The prefix of the asset paths of plugins' files.
const PLUGIN_ASSETS: &str = "plugins/";

/// The files of the plugins that may be drawn, by plugin id. gpui asks [`Assets`] for them from
/// any thread.
static PLUGIN_FILES: LazyLock<Mutex<HashMap<String, PluginFiles>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// The asset path of a file of a plugin (`icons/todo.svg`): `svg().path(…)` draws it once the
/// plugin's files are registered ([`register_plugin_files`]).
pub fn plugin_asset(plugin: &str, relative: &str) -> SharedString {
    format!("{PLUGIN_ASSETS}{plugin}/{relative}").into()
}

/// Makes a plugin's files available to [`Assets`] under [`plugin_asset`] paths.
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

/// A file of a registered plugin by its asset path (`plugins/<id>/icons/todo.svg`).
fn plugin_file(path: &str) -> Option<Cow<'static, [u8]>> {
    let (plugin, relative) = path.strip_prefix(PLUGIN_ASSETS)?.split_once('/')?;
    let files = PLUGIN_FILES.lock().unwrap().get(plugin)?.clone();
    files.read(relative)
}

/// An icon a plugin names (the `ui` interface, a tool window in the manifest).
#[derive(Clone, Debug, PartialEq)]
pub enum PluginIcon {
    /// A built-in icon by its file name: "refresh", "expand-all".
    Builtin(IconName),
    /// A full-color brand asset ("gemini"): rendered via `img`, never tinted.
    Brand(SharedString),
    /// The icon of a file type ("file:main.rs") or a folder ("folder", "folder-open"), in its own
    /// color.
    File(FileIcon),
    /// An SVG of the plugin's folder ("icons/todo.svg"), as an asset path.
    Asset(SharedString),
}

impl PluginIcon {
    /// The icon in a box of [`ICON_SIZE`]: in `color`, a file type or brand icon in its own.
    pub fn render(&self, color: Hsla) -> Div {
        match self {
            PluginIcon::Builtin(name) => source_icon(&IconSource::Builtin(*name), color),
            PluginIcon::Brand(path) => div()
                .flex_none()
                .size(px(ICON_SIZE))
                .child(img(path.clone()).size_full()),
            PluginIcon::File(file) => file.render(),
            PluginIcon::Asset(path) => source_icon(&IconSource::Asset(path.clone()), color),
        }
    }

    /// The asset path gpui draws.
    pub fn path(&self) -> SharedString {
        match self {
            PluginIcon::Builtin(name) => name.path().into(),
            PluginIcon::Brand(path) => path.clone(),
            PluginIcon::File(file) => file.source.path(),
            PluginIcon::Asset(path) => path.clone(),
        }
    }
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

/// An icon by its asset path (a plugin's SVG), like [`icon`].
pub fn icon_at(path: impl Into<SharedString>, color: Hsla) -> Svg {
    svg()
        .path(path.into())
        .flex_none()
        .size(px(ICON_SIZE))
        .text_color(color)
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

/// A tree's disclosure chevron, `openness` of the way from closed (pointing right, 0) to open
/// (down, 1): in between, it is turning ([`crate::base::motion::Disclosure::chevron`]).
pub fn chevron(openness: f32, color: Hsla) -> Svg {
    if openness <= 0. {
        return icon(IconName::ChevronRight, color);
    }
    if openness >= 1. {
        return icon(IconName::ChevronDown, color);
    }
    icon(IconName::ChevronRight, color).with_transformation(gpui::Transformation::rotate(
        gpui::radians(openness * std::f32::consts::FRAC_PI_2),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::theme::Theme;

    #[test]
    fn every_icon_is_a_valid_svg() {
        for icon in IconName::ALL {
            let source = std::str::from_utf8(icon.source()).unwrap();
            assert!(source.trim_start().starts_with("<svg"), "{icon:?}");
            assert!(source.contains("viewBox=\"0 0 16 16\""), "{icon:?}");
        }
    }

    #[test]
    fn chatgpt_uses_its_own_monochrome_mark() {
        let icon = agent_icon_name(&flux_agent::AgentIcon::ChatGpt);
        assert_eq!(icon.path(), "icons/chatgpt.svg");
    }

    #[test]
    fn icons_by_file_name() {
        assert_eq!(IconName::from_file_name("refresh"), Some(IconName::Refresh));
        assert_eq!(
            IconName::from_file_name("file-plus"),
            Some(IconName::FilePlus)
        );
        // File types are icons of the sets of file icons (plugins), not Flux's own.
        assert_eq!(IconName::from_file_name("file-rust"), None);
        assert_eq!(IconName::from_file_name("puzzle"), Some(IconName::Puzzle));
        assert_eq!(IconName::from_file_name("nothing"), None);
        for icon in IconName::ALL {
            let name = icon
                .path()
                .strip_prefix("icons/")
                .unwrap()
                .strip_suffix(".svg")
                .unwrap();
            assert_eq!(IconName::from_file_name(name), Some(*icon));
        }
    }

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

    #[test]
    fn assets_are_found_by_path() {
        let source = Assets.load(IconName::Search.path()).unwrap();
        assert!(source.is_some());
        let logo = Assets.load(LOGO).unwrap().unwrap();
        assert!(std::str::from_utf8(&logo).unwrap().contains("<svg"));
        assert!(Assets.load("icons/missing.svg").unwrap().is_none());
    }

    #[test]
    fn without_a_set_files_and_folders_are_plain() {
        let ui = Theme::flux_night().ui;
        assert_eq!(
            builtin_file_icon("main.rs", &ui),
            FileIcon::builtin(IconName::File, ui.text_muted)
        );
        assert!(!builtin_file_icon("main.rs", &ui).multicolor);
    }

    /// Directory icons are filled; the open one differs from the closed one.
    #[test]
    fn folders_open_and_closed() {
        let ui = Theme::flux_night().ui;
        assert_eq!(
            builtin_folder_icon(false, &ui).source,
            IconSource::Builtin(IconName::Folder)
        );
        assert_eq!(
            builtin_folder_icon(true, &ui).source,
            IconSource::Builtin(IconName::FolderOpen)
        );
        assert_eq!(builtin_folder_icon(true, &ui).color, ui.folder);
    }
}
