//! Reading a theme file: its base, its colors, its syntax styles.

use gpui::{Hsla, Rgba, SharedString, rgb, rgba};

use crate::api::Appearance;
use crate::model::theme::{SyntaxStyle, TerminalColors, Theme, ThemeFile, UI_TOKENS, UiColors};

/// The files of the bundled themes (the plugin `flux.themes`): the bases of dark and light themes.
pub(in crate::model::theme) const FLUX_NIGHT_FILE: &str =
    include_str!("../../../../../../plugins/themes/themes/flux-night.toml");

pub(in crate::model::theme) const FLUX_DAY_FILE: &str =
    include_str!("../../../../../../plugins/themes/themes/flux-day.toml");

/// The files of Native, the default palette: Flux has a theme before the plugins are read, and when
/// the chosen one is gone.
pub(in crate::model::theme) const NATIVE_DARK_FILE: &str =
    include_str!("../../../../../../plugins/themes/themes/native-dark.toml");

pub(in crate::model::theme) const NATIVE_LIGHT_FILE: &str =
    include_str!("../../../../../../plugins/themes/themes/native-light.toml");

/// Reads a theme file (`docs/themes.md`): what it doesn't name comes from the base of its
/// appearance — Flux Night for a dark theme, Flux Day for a light one.
pub fn parse_theme(text: &str) -> Result<Theme, String> {
    let file = read_theme_file(text)?;
    let mut theme = Theme::base(file.appearance);
    apply_theme_file(file, &mut theme, false)?;
    Ok(theme)
}

/// A theme that names everything: the bundled ones.
pub(in crate::model::theme) fn parse_base(text: &str) -> Result<Theme, String> {
    let file = read_theme_file(text)?;
    let unset: Hsla = gpui::transparent_black();
    let mut theme = Theme {
        name: SharedString::default(),
        appearance: file.appearance,
        ui: UiColors::filled(unset),
        terminal: TerminalColors {
            foreground: unset,
            background: unset,
            cursor: unset,
            ansi: [unset; 16],
        },
        syntax: Vec::new(),
    };
    apply_theme_file(file, &mut theme, true)?;
    Ok(theme)
}

fn read_theme_file(text: &str) -> Result<ThemeFile, String> {
    let mut table: toml::Table = text
        .parse()
        .map_err(|err: toml::de::Error| err.message().trim().to_string())?;
    if let Some(key) = table.keys().find(|key| {
        !matches!(
            key.as_str(),
            "name" | "appearance" | "ui" | "syntax" | "terminal"
        )
    }) {
        return Err(format!(
            "unknown key `{key}` (name, appearance, [ui], [syntax], [terminal])"
        ));
    }
    let name = match table.remove("name") {
        Some(toml::Value::String(name)) if !name.trim().is_empty() => name,
        _ => return Err("`name` is missing: the name people choose the theme by".into()),
    };
    let appearance = match table.remove("appearance") {
        Some(toml::Value::String(appearance)) if appearance == "dark" => Appearance::Dark,
        Some(toml::Value::String(appearance)) if appearance == "light" => Appearance::Light,
        _ => return Err("`appearance` is \"dark\" or \"light\"".into()),
    };
    let mut section = |key: &str| match table.remove(key) {
        None => Ok(toml::Table::new()),
        Some(toml::Value::Table(section)) => Ok(section),
        Some(_) => Err(format!("`{key}` is a table: [{key}]")),
    };
    Ok(ThemeFile {
        name,
        appearance,
        ui: section("ui")?,
        syntax: section("syntax")?,
        terminal: section("terminal")?,
    })
}

/// Puts what the file names into `theme`. `complete`: the file must name every token, the whole
/// terminal and some scopes (a bundled theme).
fn apply_theme_file(file: ThemeFile, theme: &mut Theme, complete: bool) -> Result<(), String> {
    theme.name = file.name.into();
    theme.appearance = file.appearance;
    for (key, value) in &file.ui {
        if key == "graph_lanes" {
            theme.ui.graph_lanes = colors(value, "ui.graph_lanes")?;
            continue;
        }
        let slot = theme
            .ui
            .token_mut(key)
            .ok_or_else(|| format!("ui: unknown token `{key}`"))?;
        *slot = color(value, &format!("ui.{key}"))?;
    }
    // Tokens newer than most themes: a theme with an island or a text of its own that doesn't name
    // them has them from its own colors, not from those of the base. The middle island is the
    // background the theme gives to programs, so a theme that Flux 0.9.0 reads too (`editor` is a
    // mistake there) can still have panels of another shade than the code.
    let names = |token: &str| file.ui.contains_key(token);
    if names("island") && !names("editor") {
        let background = file.terminal.get("background");
        theme.ui.editor = match background {
            Some(background) => color(background, "terminal.background")?,
            None => theme.ui.island,
        };
    }
    if (names("foreground") || names("text_muted")) && !names("text_soft") {
        theme.ui.text_soft = halfway(theme.ui.foreground, theme.ui.text_muted);
    }
    for (scope, value) in &file.syntax {
        let valid = !scope.is_empty()
            && scope.chars().all(|c| {
                c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-')
            });
        if !valid {
            return Err(format!(
                "syntax: `{scope}` — a highlight scope, like \"keyword\" or \"function.method\""
            ));
        }
        let style = syntax_style(value, &format!("syntax.{scope}"))?;
        match theme.syntax.iter_mut().find(|(known, _)| known == scope) {
            Some((_, slot)) => *slot = style,
            None => theme.syntax.push((scope.clone(), style)),
        }
    }
    for (key, value) in &file.terminal {
        let what = format!("terminal.{key}");
        match key.as_str() {
            "foreground" => theme.terminal.foreground = color(value, &what)?,
            "background" => theme.terminal.background = color(value, &what)?,
            "cursor" => theme.terminal.cursor = color(value, &what)?,
            "ansi" => theme.terminal.ansi = colors(value, &what)?,
            _ => {
                return Err(format!(
                    "terminal: unknown key `{key}` (foreground, background, cursor, ansi)"
                ));
            }
        }
    }
    if complete {
        let missing: Vec<&str> = UI_TOKENS
            .iter()
            .copied()
            .chain(["graph_lanes"])
            .filter(|token| !file.ui.contains_key(*token))
            .collect();
        if !missing.is_empty() {
            return Err(format!("ui: missing {}", missing.join(", ")));
        }
        for key in ["foreground", "background", "cursor", "ansi"] {
            if !file.terminal.contains_key(key) {
                return Err(format!("terminal: missing {key}"));
            }
        }
        if theme.syntax.is_empty() {
            return Err("syntax: no scopes".into());
        }
    }
    Ok(())
}

/// The color halfway between two.
fn halfway(one: Hsla, other: Hsla) -> Hsla {
    let (one, other) = (Rgba::from(one), Rgba::from(other));
    Hsla::from(Rgba {
        r: (one.r + other.r) / 2.,
        g: (one.g + other.g) / 2.,
        b: (one.b + other.b) / 2.,
        a: (one.a + other.a) / 2.,
    })
}

/// "#rrggbb" or "#rrggbbaa".
pub(in crate::model::theme) fn color(value: &toml::Value, what: &str) -> Result<Hsla, String> {
    let wrong = || format!("{what}: a color is \"#rrggbb\" or \"#rrggbbaa\"");
    let text = value.as_str().ok_or_else(wrong)?;
    let hex = text.strip_prefix('#').ok_or_else(wrong)?;
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(wrong());
    }
    let number = u32::from_str_radix(hex, 16).map_err(|_| wrong())?;
    match hex.len() {
        6 => Ok(rgb(number).into()),
        8 => Ok(rgba(number).into()),
        _ => Err(wrong()),
    }
}

/// A list of `N` colors.
pub(in crate::model::theme) fn colors<const N: usize>(
    value: &toml::Value,
    what: &str,
) -> Result<[Hsla; N], String> {
    let items = value
        .as_array()
        .filter(|items| items.len() == N)
        .ok_or_else(|| format!("{what}: a list of {N} colors"))?;
    let mut colors = [gpui::transparent_black(); N];
    for (index, item) in items.iter().enumerate() {
        colors[index] = color(item, &format!("{what}[{index}]"))?;
    }
    Ok(colors)
}

/// A color, or `{ color = "#…", bold = true, italic = true }`.
pub(in crate::model::theme) fn syntax_style(
    value: &toml::Value,
    what: &str,
) -> Result<SyntaxStyle, String> {
    if value.is_str() {
        return Ok(SyntaxStyle {
            color: color(value, what)?,
            bold: false,
            italic: false,
        });
    }
    let table = value
        .as_table()
        .ok_or_else(|| format!("{what}: a color or {{ color, bold, italic }}"))?;
    let mut style = SyntaxStyle {
        color: color(
            table
                .get("color")
                .ok_or_else(|| format!("{what}: no color"))?,
            what,
        )?,
        bold: false,
        italic: false,
    };
    for (key, value) in table {
        match key.as_str() {
            "color" => {}
            "bold" | "italic" => {
                let on = value
                    .as_bool()
                    .ok_or_else(|| format!("{what}.{key}: true or false"))?;
                if key == "bold" {
                    style.bold = on;
                } else {
                    style.italic = on;
                }
            }
            _ => return Err(format!("{what}: unknown key `{key}` (color, bold, italic)")),
        }
    }
    Ok(style)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_names_what_it_changes() {
        let theme = parse_theme(
            "name = \"Dusk\"\nappearance = \"dark\"\n[ui]\naccent = \"#ff0000\"\n\
             [syntax]\nkeyword = { color = \"#00ff00\", italic = true }\n\"markup.heading\" = \
             \"#0000ff\"\n[terminal]\ncursor = \"#00ff0080\"\n",
        )
        .unwrap();
        let night = Theme::flux_night();
        assert_eq!(theme.name.as_ref(), "Dusk");
        assert_eq!(theme.ui.accent, Hsla::from(rgb(0xff0000)));
        assert_eq!(theme.ui.island, night.ui.island);
        assert_eq!(theme.terminal.cursor, Hsla::from(rgba(0x00ff0080)));
        assert_eq!(theme.terminal.ansi, night.terminal.ansi);
        let keyword = theme.style_for("keyword").unwrap();
        assert!(keyword.italic && !keyword.bold);
        // A scope of its own goes after the base's, which keep their places.
        let scopes = theme.syntax_scopes();
        assert_eq!(scopes[..night.syntax.len()], night.syntax_scopes()[..]);
        assert_eq!(scopes.last(), Some(&"markup.heading"));
        let light = parse_theme("name = \"Dawn\"\nappearance = \"light\"\n").unwrap();
        assert_eq!(light.ui, Theme::flux_day().ui);
    }

    /// Themes made before 0.10.0 don't name the newer tokens: they get them from their own colors.
    #[test]
    fn a_theme_without_the_newer_tokens_has_them_from_its_own() {
        let head = "name = \"Dusk\"\nappearance = \"dark\"\n[ui]\n";
        let old = parse_theme(&format!(
            "{head}island = \"#101010\"\nforeground = \"#ffffff\"\ntext_muted = \"#010101\"\n"
        ))
        .unwrap();
        assert_eq!(old.ui.editor, Hsla::from(rgb(0x101010)));
        let with_terminal = parse_theme(&format!(
            "{head}island = \"#10101080\"\n[terminal]\nbackground = \"#0c0c0c\"\n"
        ))
        .unwrap();
        assert_eq!(with_terminal.ui.editor, Hsla::from(rgb(0x0c0c0c)));
        assert_eq!(with_terminal.ui.island, Hsla::from(rgba(0x10101080)));
        let soft = Rgba::from(old.ui.text_soft);
        assert!((soft.r - 128. / 255.).abs() < 0.01, "{soft:?}");
        let new = parse_theme(&format!(
            "{head}island = \"#101010\"\neditor = \"#202020\"\ntext_soft = \"#abcdef\"\n"
        ))
        .unwrap();
        assert_eq!(new.ui.editor, Hsla::from(rgb(0x202020)));
        assert_eq!(new.ui.text_soft, Hsla::from(rgb(0xabcdef)));
    }

    #[test]
    fn mistakes_in_a_theme_file_are_named() {
        let error = |text: &str| parse_theme(text).unwrap_err();
        let head = "name = \"X\"\nappearance = \"dark\"\n";
        assert!(error("appearance = \"dark\"\n").contains("name"));
        assert!(error("name = \"X\"\nappearance = \"sepia\"\n").contains("appearance"));
        assert!(error(&format!("{head}colour = 1\n")).contains("`colour`"));
        assert!(error(&format!("{head}[ui]\nacent = \"#ffffff\"\n")).contains("`acent`"));
        assert!(error(&format!("{head}[ui]\naccent = \"red\"\n")).contains("ui.accent"));
        assert!(error(&format!("{head}[ui]\naccent = \"#fff\"\n")).contains("ui.accent"));
        assert!(error(&format!("{head}[terminal]\nansi = [\"#000000\"]\n")).contains("16"));
        assert!(error(&format!("{head}[terminal]\nbold = \"#000000\"\n")).contains("`bold`"));
        assert!(error(&format!("{head}[syntax]\nKeyword = \"#000000\"\n")).contains("Keyword"));
        let size = format!("{head}[syntax]\nkeyword = {{ color = \"#000000\", size = 2 }}\n");
        assert!(error(&size).contains("`size`"));
        assert!(error(&format!("{head}[ui]\ngraph_lanes = [\"#000000\"]\n")).contains("8"));
        // A base names everything.
        assert!(parse_base(head).unwrap_err().contains("missing"));
    }
}
