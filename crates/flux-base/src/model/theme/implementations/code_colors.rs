//! The colors of the code chosen apart from the theme (Settings → Appearance): those of another
//! scheme, or the near-gray [`MONO`].

use gpui::{App, Hsla, SharedString, rgb};

use crate::api::Appearance;
use crate::model::theme::implementations::accent::{TEXT, readable};
use crate::model::theme::{SyntaxStyle, Theme, by_name, schemes};
use crate::settings;

/// The set of the code's colors no scheme has: shades of gray.
pub const MONO: &str = "Mono";

/// The sets that may be chosen for the code of a theme of this `appearance`: the schemes', then
/// [`MONO`].
pub fn code_color_sets(appearance: Appearance, cx: &App) -> Vec<SharedString> {
    schemes(cx)
        .into_iter()
        .filter(|scheme| scheme.theme(appearance).is_some())
        .map(|scheme| scheme.name)
        .chain([MONO.into()])
        .collect()
}

/// `theme` with the colors of the code the settings choose: a set that is gone, or has none for the
/// theme's appearance, leaves its own.
pub(in crate::model::theme) fn with_chosen_code_colors(theme: Theme, cx: &App) -> Theme {
    let Some(set) = settings::appearance(cx).syntax else {
        return theme;
    };
    if set == MONO {
        return with_mono(theme);
    }
    let source = schemes(cx)
        .into_iter()
        .find(|scheme| scheme.name.as_ref() == set)
        .and_then(|scheme| scheme.theme(theme.appearance).cloned())
        .filter(|name| *name != theme.name)
        .and_then(|name| by_name(&name, cx));
    match source {
        Some(source) => with_code_of(theme, &source),
        None => theme,
    }
}

/// `theme` with the code of `source`: its plain text and comments stay its own. A color that
/// wouldn't read on the editor is a little lighter or darker.
fn with_code_of(mut theme: Theme, source: &Theme) -> Theme {
    let (plain, own_plain) = (plain(source), plain(&theme));
    for (scope, style) in &source.syntax {
        if scope == "comment" {
            continue;
        }
        let color = match style.color == plain {
            true => own_plain,
            false => readable(style.color, &[theme.ui.editor], TEXT),
        };
        let style = SyntaxStyle { color, ..*style };
        match theme.syntax.iter_mut().find(|(known, _)| known == scope) {
            Some((_, slot)) => *slot = style,
            None => theme.syntax.push((scope.clone(), style)),
        }
    }
    theme
}

/// The color of the code that is neither a word of the language nor a value: names, punctuation.
fn plain(theme: &Theme) -> Hsla {
    theme
        .style_for("variable")
        .map_or(theme.ui.foreground, |style| style.color)
}

fn with_mono(mut theme: Theme) -> Theme {
    let [keyword, function, string, kind, literal] = match theme.appearance {
        Appearance::Dark => [0xbdc1c4, 0xe3e4e4, 0xa6b3b0, 0xc2beba, 0xb6b5b4],
        Appearance::Light => [0x4d5053, 0x151719, 0x495b58, 0x5a4d42, 0x636060],
    }
    .map(|color| readable(Hsla::from(rgb(color)), &[theme.ui.editor], TEXT));
    let plain = plain(&theme);
    for (scope, style) in &mut theme.syntax {
        style.color = match scope.as_str() {
            "comment" => style.color,
            "keyword" | "tag" | "punctuation.special" | "variable.builtin" => keyword,
            "function" | "attribute" | "text.title" => function,
            "string" | "string.special" | "text.reference" | "text.uri" => string,
            "type" | "type.builtin" | "constructor" | "label" => kind,
            "number" | "boolean" | "constant" | "escape" | "string.escape" | "text.literal" => {
                literal
            }
            _ => plain,
        };
    }
    theme
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::theme::{contrast, parse_theme};

    fn color(theme: &Theme, scope: &str) -> Hsla {
        theme.style_for(scope).unwrap().color
    }

    #[test]
    fn the_code_takes_the_colors_of_another_scheme() {
        for appearance in [Appearance::Dark, Appearance::Light] {
            let (native, flux) = (Theme::native(appearance), Theme::base(appearance));
            let theme = with_code_of(native.clone(), &flux);
            assert_eq!(color(&theme, "keyword"), color(&flux, "keyword"));
            assert!(theme.style_for("text.title").unwrap().bold);
            // The plain text and the comments are of the theme shown, the scopes keep their places.
            assert_eq!(color(&theme, "variable"), color(&native, "variable"));
            assert_eq!(color(&theme, "comment"), color(&native, "comment"));
            assert_eq!(theme.syntax_scopes(), native.syntax_scopes());
            assert_eq!(theme.ui, native.ui);
        }
    }

    #[test]
    fn the_code_reads_whatever_colors_are_chosen() {
        let faint = parse_theme(
            "name = \"Faint\"\nappearance = \"dark\"\n[syntax]\nkeyword = \"#30353f\"\n\
             \"markup.heading\" = \"#223344\"\n",
        )
        .unwrap();
        let native = Theme::native(Appearance::Dark);
        let theme = with_code_of(native.clone(), &faint);
        for scope in ["keyword", "markup.heading"] {
            assert!(contrast(color(&theme, scope), native.ui.editor) >= TEXT);
        }
        // A scope only the source has goes after the others.
        assert_eq!(theme.syntax_scopes().last(), Some(&"markup.heading"));
        for appearance in [Appearance::Dark, Appearance::Light] {
            for theme in [Theme::native(appearance), Theme::base(appearance)] {
                let mono = with_mono(theme.clone());
                assert_eq!(mono.syntax_scopes(), theme.syntax_scopes());
                for (scope, style) in mono.syntax.iter().filter(|(scope, _)| scope != "comment") {
                    let found = contrast(style.color, mono.ui.editor);
                    assert!(found >= TEXT, "{}: {scope}: {found:.2}", theme.name);
                }
                assert_ne!(color(&mono, "keyword"), color(&theme, "keyword"));
            }
        }
    }
}
