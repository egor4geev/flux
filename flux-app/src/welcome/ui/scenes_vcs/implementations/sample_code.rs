use crate::welcome::ui::scenes::CodeLine;

/// The project's `color.rs` once the short form is parsed: the change the commit takes, and
/// Claude's edit in the other picture.
pub(in crate::welcome::ui::scenes_vcs) const COLOR_RS: &[CodeLine] = &[
    &[
        (Some("keyword"), "impl "),
        (Some("type"), "Color"),
        (None, " {"),
    ],
    &[(
        Some("comment"),
        "    /// Parses `#rrggbb` and the short `#rgb`.",
    )],
    &[
        (Some("keyword"), "    pub fn "),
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
        (Some("keyword"), "        let "),
        (None, "digits = hex."),
        (Some("function"), "strip_prefix"),
        (None, "("),
        (Some("string"), "'#'"),
        (None, ")?;"),
    ],
    &[
        (Some("keyword"), "        let "),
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

/// `color.rs` before Claude's edit: the long form only.
pub(in crate::welcome::ui::scenes_vcs) const COLOR_RS_BEFORE: &[CodeLine] = &[
    &[
        (Some("keyword"), "impl "),
        (Some("type"), "Color"),
        (None, " {"),
    ],
    &[(Some("comment"), "    /// Parses `#rrggbb`.")],
    &[
        (Some("keyword"), "    pub fn "),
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
        (Some("keyword"), "        let "),
        (None, "digits = hex."),
        (Some("function"), "strip_prefix"),
        (None, "("),
        (Some("string"), "'#'"),
        (None, ")?;"),
    ],
    &[
        (Some("keyword"), "        let "),
        (None, "(r, g, b) = "),
        (Some("function"), "parse_long"),
        (None, "(digits)?;"),
    ],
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code_before_and_after_the_edit_differ_where_the_marks_are() {
        let text = |line: CodeLine| line.iter().map(|(_, text)| *text).collect::<String>();
        assert_eq!(text(COLOR_RS[0]), text(COLOR_RS_BEFORE[0]));
        assert_ne!(text(COLOR_RS[1]), text(COLOR_RS_BEFORE[1]));
        assert!(text(COLOR_RS[6]).contains("parse_short"));
    }
}
