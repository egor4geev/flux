use gpui::App;

use crate::base::theme::Theme;
use crate::welcome::ui::scenes::{CodeLine, TreeRow};

// --- The sample project ---

/// The file the pictures show: `src/color.rs` of a small project ("palette"), its lines from 14.
pub const COLOR_RS: &[CodeLine] = &[
    &[
        (Some("keyword"), "impl "),
        (Some("type"), "Color"),
        (None, " {"),
    ],
    &[
        (None, "    "),
        (
            Some("comment"),
            "/// Parses `#rrggbb` and the short `#rgb`.",
        ),
    ],
    &[
        (None, "    "),
        (Some("keyword"), "pub fn "),
        (Some("function"), "from_hex"),
        (None, "(hex: &"),
        (Some("type"), "str"),
        (None, ") -> "),
        (Some("type"), "Option"),
        (None, "<"),
        (Some("type"), "Self"),
        (None, "> {"),
    ],
    &[
        (None, "        "),
        (Some("keyword"), "let "),
        (None, "digits = hex."),
        (Some("function"), "strip_prefix"),
        (None, "("),
        (Some("string"), "'#'"),
        (None, ")?;"),
    ],
    &[
        (None, "        "),
        (Some("keyword"), "let "),
        (None, "(r, g, b) = "),
        (Some("keyword"), "match "),
        (None, "digits."),
        (Some("function"), "len"),
        (None, "() {"),
    ],
    &[
        (None, "            "),
        (Some("number"), "6"),
        (None, " => "),
        (Some("function"), "parse_long"),
        (None, "(digits)?,"),
    ],
    &[
        (None, "            "),
        (Some("number"), "3"),
        (None, " => "),
        (Some("function"), "parse_short"),
        (None, "(digits)?,"),
    ],
    &[
        (None, "            _ => "),
        (Some("keyword"), "return "),
        (Some("type"), "None"),
        (None, ","),
    ],
    &[(None, "        };")],
    &[
        (None, "        "),
        (Some("type"), "Some"),
        (None, "("),
        (Some("type"), "Color"),
        (None, "::"),
        (Some("function"), "rgb"),
        (None, "(r, g, b))"),
    ],
    &[(None, "    }")],
    &[(None, "}")],
];

/// The number of [`COLOR_RS`]'s first line.
pub const COLOR_RS_FIRST: usize = 14;

/// The line of [`COLOR_RS`] with the problem: `parse_short` isn't defined (line 20).
pub(in crate::welcome::ui::scenes) const PROBLEM_LINE: usize = 6;

/// Where `parse_short` starts in that line, in characters.
pub(in crate::welcome::ui::scenes) const PROBLEM_COLUMN: usize = 17;

pub(in crate::welcome::ui::scenes) const PROBLEM_WORD: &str = "parse_short";

/// The project's tree as the pictures show it: `src` open, color.rs selected and changed (in the
/// color version control gives changed files).
pub(in crate::welcome::ui::scenes) fn project_rows(cx: &App) -> Vec<TreeRow<'static>> {
    let ui = Theme::ui(cx);
    vec![
        TreeRow::folder(0, "src", true),
        TreeRow::file(1, "color.rs")
            .selected()
            .colored(ui.vcs_modified),
        TreeRow::file(1, "lib.rs"),
        TreeRow::file(1, "theme.rs"),
        TreeRow::folder(0, "tests", false),
        TreeRow::file(0, "Cargo.toml"),
        TreeRow::file(0, "README.md"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_problem_word_is_where_the_picture_points() {
        let line: String = COLOR_RS[PROBLEM_LINE]
            .iter()
            .map(|(_, text)| *text)
            .collect();
        let word: String = line
            .chars()
            .skip(PROBLEM_COLUMN)
            .take(PROBLEM_WORD.len())
            .collect();
        assert_eq!(word, PROBLEM_WORD);
    }
}
