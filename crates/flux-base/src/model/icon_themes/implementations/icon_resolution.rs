//! A file's and a folder's icon out of the set in use: names, prefixes, extensions.

use crate::icons::FileIcon;
use crate::model::icon_themes::{IconTheme, Rules, STATE};
use crate::theme::UiColors;

/// Longer names are lowercased into a new string; shorter ones on the stack.
const NAME_BUFFER: usize = 256;

/// A file's icon from the set in use, then from its language's plugin, then the set's default;
/// none — Flux's own.
pub fn resolve_file(file_name: &str, ui: &UiColors) -> Option<FileIcon> {
    let state = STATE.read().unwrap();
    let mut buffer = [0u8; NAME_BUFFER];
    let owned;
    let lower = match lowercase_into(file_name, &mut buffer) {
        Some(lower) => lower,
        None => {
            owned = file_name.to_ascii_lowercase();
            owned.as_str()
        }
    };
    resolve_with(state.active.as_deref(), &state.languages, lower, ui)
}

pub(in crate::model::icon_themes) fn resolve_with(
    theme: Option<&IconTheme>,
    languages: &Rules,
    lower: &str,
    ui: &UiColors,
) -> Option<FileIcon> {
    // Names and patterns before extensions, the set's before the languages' at each step: an Angular
    // template (`*.component.html`) gets its language's icon though the set knows `.html`.
    let by_name = theme
        .and_then(|theme| theme.rules.by_name(lower))
        .or_else(|| languages.by_name(lower));
    let entry = by_name
        .or_else(|| theme.and_then(|theme| theme.rules.extension(lower)))
        .or_else(|| languages.extension(lower));
    if let Some(entry) = entry {
        return Some(entry.icon(ui));
    }
    theme
        .and_then(|theme| theme.defaults.file.as_ref())
        .map(|entry| entry.icon(ui))
}

/// A folder's icon from the set in use; none — Flux's own.
pub fn resolve_folder(expanded: bool, ui: &UiColors) -> Option<FileIcon> {
    let state = STATE.read().unwrap();
    folder_with(state.active.as_deref(), expanded, ui)
}

pub(in crate::model::icon_themes) fn folder_with(
    theme: Option<&IconTheme>,
    expanded: bool,
    ui: &UiColors,
) -> Option<FileIcon> {
    let defaults = &theme?.defaults;
    let entry = if expanded {
        defaults.folder_open.as_ref().or(defaults.folder.as_ref())
    } else {
        defaults.folder.as_ref()
    };
    entry.map(|entry| entry.icon(ui))
}

/// `name` in ASCII lowercase in `buffer`, without allocating; `None` if it doesn't fit.
fn lowercase_into<'a>(name: &str, buffer: &'a mut [u8; NAME_BUFFER]) -> Option<&'a str> {
    let bytes = name.as_bytes();
    let target = buffer.get_mut(..bytes.len())?;
    target.copy_from_slice(bytes);
    target.make_ascii_lowercase();
    // ASCII lowercasing keeps UTF-8 valid: multibyte sequences have no ASCII bytes.
    std::str::from_utf8(target).ok()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::icons::{self, IconSource};
    use crate::model::icon_themes::{
        ColorRef, Entry, LanguageIcon, add_language_icon, parse_icon_theme,
    };
    use crate::theme::Theme;
    use gpui::Hsla;
    use std::time::Instant;

    /// Flux's own set, as the bundled plugin ships it.
    pub fn flux_set() -> IconTheme {
        parse_icon_theme(
            "flux.icons",
            include_str!("../../../../../../plugins/icons/icon-themes/flux.toml"),
        )
        .unwrap()
    }

    fn icon_of(theme: &IconTheme, name: &str, ui: &UiColors) -> Option<FileIcon> {
        resolve_with(
            Some(theme),
            &Rules::default(),
            &name.to_ascii_lowercase(),
            ui,
        )
    }

    /// The icon file a set gives a name, as `(file stem, color)`.
    fn stem_and_color(icon: &FileIcon) -> (String, Hsla) {
        let path = icon.source.path();
        let stem = path
            .rsplit('/')
            .next()
            .unwrap()
            .trim_end_matches(".svg")
            .to_string();
        (stem, icon.color)
    }

    /// Flux's icons before stage 8.3, for the parity test: the glyph's name and its shade.
    fn before_8_3(file_name: &str, ui: &UiColors) -> (&'static str, Hsla) {
        let lower = file_name.to_ascii_lowercase();
        match lower.as_str() {
            "cargo.toml" => ("package", ui.orange),
            "package.json" => ("package", ui.red),
            "cargo.lock" | "package-lock.json" | "yarn.lock" | "pnpm-lock.yaml" | "bun.lockb"
            | "poetry.lock" | "gemfile.lock" | "composer.lock" | "flake.lock" => ("lock", ui.dim),
            ".gitignore" | ".gitattributes" | ".gitmodules" | ".gitkeep" => ("git", ui.red),
            "dockerfile"
            | ".dockerignore"
            | "docker-compose.yml"
            | "docker-compose.yaml"
            | "compose.yml"
            | "compose.yaml" => ("docker", ui.blue),
            "readme" | "readme.md" | "readme.markdown" | "readme.txt" => ("readme", ui.teal),
            "makefile" | "gnumakefile" | "justfile" => ("shell", ui.green),
            "go.mod" | "go.sum" => ("go", ui.cyan),
            "rust-toolchain" | "rust-toolchain.toml" => ("rust", ui.orange),
            "tsconfig.json" => ("typescript", ui.blue),
            "jsconfig.json" => ("javascript", ui.amber),
            _ if lower.starts_with("license")
                || lower.starts_with("licence")
                || lower == "copying" =>
            {
                ("license", ui.amber)
            }
            _ if lower == ".env" || lower.starts_with(".env.") => ("config", ui.lime),
            _ => match lower.rsplit_once('.').map_or("", |(_, ext)| ext) {
                "rs" => ("rust", ui.orange),
                "ts" | "mts" | "cts" => ("typescript", ui.blue),
                "js" | "mjs" | "cjs" => ("javascript", ui.amber),
                "tsx" | "jsx" => ("react", ui.cyan),
                "json" | "jsonc" | "json5" => ("json", ui.amber),
                "md" | "markdown" | "mdx" => ("markdown", ui.indigo),
                "toml" => ("toml", ui.text_muted),
                "yaml" | "yml" => ("yaml", ui.pink),
                "py" | "pyi" | "pyw" => ("python", ui.blue),
                "go" => ("go", ui.cyan),
                "sh" | "bash" | "zsh" | "fish" | "ksh" => ("shell", ui.green),
                "swift" => ("swift", ui.orange),
                "c" | "m" | "mm" => ("c", ui.indigo),
                "cc" | "cpp" | "cxx" | "c++" | "ixx" | "cppm" => ("cpp", ui.indigo),
                "h" | "hpp" | "hh" | "hxx" | "h++" | "ipp" | "inl" | "tpp" | "txx" => {
                    ("header", ui.indigo)
                }
                "html" | "htm" | "xhtml" => ("html", ui.orange),
                "css" | "scss" | "sass" | "less" => ("css", ui.violet),
                "lock" => ("lock", ui.dim),
                "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" | "ico" | "bmp" | "tiff"
                | "avif" | "icns" => ("image", ui.violet),
                "zip" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "7z" | "rar" | "zst" | "dmg" => {
                    ("archive", ui.amber)
                }
                "txt" | "log" | "text" | "rst" => ("text", ui.text_muted),
                "env" | "ini" | "cfg" | "conf" | "editorconfig" | "properties" | "plist" => {
                    ("config", ui.lime)
                }
                "rb" => ("code", ui.red),
                "java" | "xml" | "svelte" => ("code", ui.orange),
                "kt" | "kts" | "wasm" | "wat" => ("code", ui.violet),
                "php" => ("code", ui.indigo),
                "lua" | "dart" => ("code", ui.blue),
                "sql" => ("code", ui.amber),
                "vue" | "zig" => ("code", ui.green),
                _ => ("file", ui.text_muted),
            },
        }
    }

    /// Names covering every rule of the table before 8.3, and some it doesn't know.
    const NAMES: &[&str] = &[
        "Cargo.toml",
        "package.json",
        "Cargo.lock",
        "package-lock.json",
        "yarn.lock",
        "pnpm-lock.yaml",
        "bun.lockb",
        "poetry.lock",
        "Gemfile.lock",
        "composer.lock",
        "flake.lock",
        ".gitignore",
        ".gitattributes",
        ".gitmodules",
        ".gitkeep",
        "Dockerfile",
        ".dockerignore",
        "docker-compose.yml",
        "docker-compose.yaml",
        "compose.yml",
        "compose.yaml",
        "README",
        "README.md",
        "readme.markdown",
        "README.txt",
        "Makefile",
        "GNUmakefile",
        "justfile",
        "go.mod",
        "go.sum",
        "rust-toolchain",
        "rust-toolchain.toml",
        "tsconfig.json",
        "jsconfig.json",
        "LICENSE",
        "LICENSE-MIT",
        "licence.txt",
        "COPYING",
        ".env",
        ".env.local",
        "main.rs",
        "a.ts",
        "a.mts",
        "a.cts",
        "a.js",
        "a.mjs",
        "a.cjs",
        "App.tsx",
        "App.jsx",
        "a.json",
        "a.jsonc",
        "a.json5",
        "a.md",
        "a.markdown",
        "a.mdx",
        "config.toml",
        "a.yaml",
        "a.yml",
        "a.py",
        "a.pyi",
        "a.pyw",
        "a.go",
        "a.sh",
        "a.bash",
        "a.zsh",
        "a.fish",
        "a.ksh",
        "a.swift",
        "a.c",
        "a.h",
        "a.cc",
        "a.cpp",
        "a.cxx",
        "a.hpp",
        "a.hh",
        "a.m",
        "a.mm",
        "a.html",
        "a.htm",
        "a.xhtml",
        "a.css",
        "a.scss",
        "a.sass",
        "a.less",
        "x.lock",
        "a.png",
        "a.jpg",
        "a.jpeg",
        "a.gif",
        "a.svg",
        "a.webp",
        "a.ico",
        "a.bmp",
        "a.tiff",
        "a.avif",
        "a.icns",
        "a.zip",
        "a.tar",
        "archive.tar.gz",
        "a.tgz",
        "a.bz2",
        "a.xz",
        "a.7z",
        "a.rar",
        "a.zst",
        "a.dmg",
        "a.txt",
        "a.log",
        "a.text",
        "a.rst",
        "x.env",
        "a.ini",
        "a.cfg",
        "a.conf",
        "a.editorconfig",
        "a.properties",
        "a.plist",
        "a.rb",
        "a.java",
        "a.xml",
        "a.svelte",
        "a.kt",
        "a.kts",
        "a.wasm",
        "a.wat",
        "a.php",
        "a.lua",
        "a.dart",
        "a.sql",
        "a.vue",
        "a.zig",
        "types.d.ts",
        "LIB.RS",
        "Без расширения",
        "trailing.",
        "no_extension",
        ".bashrc",
        "Dockerfile.dev",
        "notes.md.txt",
        "a.unknown",
    ];

    #[test]
    fn the_flux_set_draws_what_flux_drew_before() {
        let ui = Theme::flux_night().ui;
        let set = flux_set();
        for name in NAMES {
            let (stem, color) = before_8_3(name, &ui);
            let found = icon_of(&set, name, &ui)
                .map(|icon| stem_and_color(&icon))
                .unwrap_or_else(|| ("file".to_string(), ui.text_muted));
            assert_eq!(found, (stem.to_string(), color), "{name}");
        }
    }

    #[test]
    fn exact_names_beat_prefixes_beat_extensions() {
        let set = parse_icon_theme(
            "test.set",
            r##"
name = "Test"
[file-names]
"Special.TXT" = { icon = "icons/special.svg", color = "red" }
[name-prefixes]
"lic" = { icon = "icons/short.svg", color = "blue" }
"license" = { icon = "icons/long.svg", color = "green" }
[extensions]
"txt" = { icon = "icons/text.svg", color = "dim" }
"d.ts" = { icon = "icons/dts.svg", color = "cyan" }
"ts" = { icon = "icons/ts.svg", color = "blue" }
"tar.gz" = { icon = "icons/tgz.svg", color = "amber" }
"##,
        )
        .unwrap();
        let ui = Theme::flux_night().ui;
        let stem = |name: &str| icon_of(&set, name, &ui).map(|icon| stem_and_color(&icon).0);
        assert_eq!(stem("special.txt").as_deref(), Some("special"));
        assert_eq!(
            stem("LICENSE.txt").as_deref(),
            Some("long"),
            "the longest prefix"
        );
        assert_eq!(stem("lichen.txt").as_deref(), Some("short"));
        assert_eq!(stem("notes.txt").as_deref(), Some("text"));
        assert_eq!(
            stem("index.d.ts").as_deref(),
            Some("dts"),
            "the longest extension"
        );
        assert_eq!(stem("index.ts").as_deref(), Some("ts"));
        assert_eq!(stem("a.b.tar.gz").as_deref(), Some("tgz"));
        assert_eq!(stem("plain.gz"), None);
        assert_eq!(stem("Makefile"), None);
        assert_eq!(stem(""), None);
    }

    #[test]
    fn language_icons_come_after_the_set_and_before_its_default() {
        let set = parse_icon_theme(
            "test.set",
            r##"
name = "Test"
[defaults]
file = { icon = "icons/file.svg", color = "dim" }
[extensions]
"rs" = { icon = "icons/rust.svg", color = "orange" }
"##,
        )
        .unwrap();
        let mut languages = Rules::default();
        for (extension, icon) in [("rs", "icons/ferris.svg"), ("kt", "icons/kotlin.svg")] {
            add_language_icon(
                &mut languages,
                &LanguageIcon {
                    plugin: "test.lang".into(),
                    extensions: vec![extension.into()],
                    file_names: vec!["Kotlinfile".into()],
                    file_patterns: Vec::new(),
                    icon: icon.into(),
                    color: Some("violet".into()),
                },
                Entry {
                    source: IconSource::Asset(icons::plugin_asset("test.lang", icon)),
                    color: Some(ColorRef::Token(|ui| ui.violet)),
                    tint: None,
                },
            );
        }
        let ui = Theme::flux_night().ui;
        let stem = |name: &str| {
            resolve_with(Some(&set), &languages, &name.to_ascii_lowercase(), &ui)
                .map(|icon| stem_and_color(&icon).0)
        };
        assert_eq!(stem("main.rs").as_deref(), Some("rust"), "the set wins");
        assert_eq!(
            stem("Main.kt").as_deref(),
            Some("kotlin"),
            "then the language's"
        );
        assert_eq!(stem("kotlinfile").as_deref(), Some("kotlin"));
        assert_eq!(
            stem("notes.xyz").as_deref(),
            Some("file"),
            "then the set's default"
        );
        let without_set = resolve_with(None, &languages, "main.rs", &ui).unwrap();
        assert_eq!(stem_and_color(&without_set).0, "ferris");
        assert_eq!(resolve_with(None, &languages, "notes.xyz", &ui), None);
    }

    #[test]
    fn colors_follow_the_theme_and_full_color_icons_keep_theirs() {
        let set = parse_icon_theme(
            "test.set",
            r##"
name = "Test"
[defaults]
folder = { icon = "icons/folder.svg", color = "folder" }
[extensions]
"rs" = { icon = "icons/rust.svg", color = "orange" }
"go" = { icon = "icons/go.svg", color = "#00add8" }
"py" = { icon = "icons/python.svg", tint = "blue" }
"ts" = { icon = "icons/ts.svg" }
"##,
        )
        .unwrap();
        let night = Theme::flux_night().ui;
        let mut other = night;
        other.orange = gpui::rgb(0x123456).into();
        other.folder = gpui::rgb(0x654321).into();
        let rust = |ui: &UiColors| icon_of(&set, "a.rs", ui).unwrap();
        assert_eq!(rust(&night).color, night.orange);
        assert_eq!(
            rust(&other).color,
            other.orange,
            "a shade of the theme in use"
        );
        assert!(!rust(&night).multicolor);
        let go = icon_of(&set, "a.go", &other).unwrap();
        assert_eq!(go.color, Hsla::from(gpui::rgb(0x00add8)));
        let python = icon_of(&set, "a.py", &night).unwrap();
        assert!(python.multicolor);
        assert_eq!(python.color, night.blue, "a full-color icon's tint");
        let ts = icon_of(&set, "a.ts", &night).unwrap();
        assert!(ts.multicolor);
        assert_eq!(ts.color, night.text_muted);
        assert_eq!(
            folder_with(Some(&set), true, &other).unwrap().color,
            other.folder,
            "an open folder takes the closed one's icon when the set has none"
        );
    }

    #[test]
    fn missing_svgs_fall_back() {
        let mut set = parse_icon_theme(
            "test.set",
            r##"
name = "Test"
[defaults]
file = { icon = "icons/gone.svg", color = "dim" }
[extensions]
"rs" = { icon = "icons/rust.svg", color = "orange" }
"go" = { icon = "icons/gone.svg", color = "cyan" }
"##,
        )
        .unwrap();
        let missing = set.drop_missing(|path| path == "icons/rust.svg");
        assert_eq!(missing, ["icons/gone.svg"]);
        let ui = Theme::flux_night().ui;
        assert!(icon_of(&set, "a.rs", &ui).is_some());
        assert_eq!(icon_of(&set, "a.go", &ui), None);
    }

    #[test]
    fn lowercasing_on_the_stack() {
        let mut buffer = [0u8; NAME_BUFFER];
        assert_eq!(lowercase_into("Main.RS", &mut buffer), Some("main.rs"));
        let mut buffer = [0u8; NAME_BUFFER];
        assert_eq!(lowercase_into("Файл.TXT", &mut buffer), Some("Файл.txt"));
        let long = "A".repeat(NAME_BUFFER + 1);
        let mut buffer = [0u8; NAME_BUFFER];
        assert_eq!(lowercase_into(&long, &mut buffer), None);
    }

    /// A smoke test of the cost per row: the lookups are map hits, no parsing.
    #[test]
    fn resolving_is_cheap() {
        let set = flux_set();
        let ui = Theme::flux_night().ui;
        let languages = Rules::default();
        let start = Instant::now();
        let rounds = 200;
        for _ in 0..rounds {
            for name in NAMES {
                let mut buffer = [0u8; NAME_BUFFER];
                let lower = lowercase_into(name, &mut buffer).unwrap();
                std::hint::black_box(resolve_with(Some(&set), &languages, lower, &ui));
            }
        }
        let per_call = start.elapsed() / (rounds * NAMES.len()) as u32;
        eprintln!("resolve_with: {per_call:?} per name");
        // Debug builds are slow; this only catches something going quadratic.
        assert!(per_call.as_micros() < 50, "{per_call:?}");
    }
}
