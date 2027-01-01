use std::borrow::Cow;

use crate::debug::model::values::ValueTone;

/// A longer value doesn't fit any window: whole, it is copied and shown in a tooltip.
const LONGEST: usize = 1000;

const WORDS: &[&str] = &[
    "true",
    "false",
    "True",
    "False",
    "null",
    "nullptr",
    "NULL",
    "nil",
    "None",
    "undefined",
    "NaN",
    "nan",
    "inf",
    "Infinity",
    "-Infinity",
];

pub(crate) fn tone(value: &str) -> ValueTone {
    let value = value.trim();
    if WORDS.contains(&value) {
        return ValueTone::Word;
    }
    // Rust's `b"…"`, Python's `b'…'` and `f'…'`, C++'s `L"…"`, Rust's `&"…"`.
    let quoted = value.trim_start_matches(['b', 'r', 'u', 'L', '&']);
    if quoted.starts_with(['"', '\'', '`']) {
        return ValueTone::Text;
    }
    match is_number(value) {
        true => ValueTone::Number,
        false => ValueTone::Plain,
    }
}

/// `-12`, `3.14`, `1e-9`, `0x7ffe`, `1_000`, `48u64`, `12n`; not `10 files` and not `1.2.3`.
fn is_number(value: &str) -> bool {
    let digits = value.trim_start_matches(['-', '+']);
    if !digits.starts_with(|first: char| first.is_ascii_digit()) {
        return false;
    }
    if let Some(hex) = digits.strip_prefix("0x") {
        return !hex.is_empty() && hex.bytes().all(|byte| byte.is_ascii_hexdigit());
    }
    let body = digits.trim_end_matches(|last: char| last.is_ascii_alphanumeric());
    let tail = &digits[body.len()..];
    let whole = [body, tail].concat().replace('_', "");
    let number = whole.trim_end_matches(|last: char| last.is_ascii_alphabetic());
    let kind = whole[number.len()..].len();
    whole.parse::<f64>().is_ok()
        || number.parse::<f64>().is_ok() && kind <= 1
        || [
            "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize",
        ]
        .iter()
        .chain(&["f32", "f64"])
        .any(|kind| {
            whole
                .strip_suffix(kind)
                .is_some_and(|number| number.parse::<f64>().is_ok())
        })
}

/// `value` without its line ends, which are seen as ⏎, and not too long.
pub(crate) fn in_line(value: &str) -> Cow<'_, str> {
    let cut = value.char_indices().nth(LONGEST).map(|(end, _)| end);
    if cut.is_none() && !value.contains(['\n', '\r', '\t']) {
        return Cow::Borrowed(value);
    }
    let mut line = (value[..cut.unwrap_or(value.len())])
        .replace("\r\n", "⏎")
        .replace(['\n', '\r'], "⏎")
        .replace('\t', " ");
    if cut.is_some() {
        line.push('…');
    }
    Cow::Owned(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_told_by_how_it_is_written() {
        let all = |tone_is: ValueTone, values: &[&str]| {
            for value in values {
                assert_eq!(tone(value), tone_is, "{value}");
            }
        };
        all(
            ValueTone::Text,
            &["\"a\"", "'a'", "`a`", "b\"a\"", "b'a'", "&\"a\"", "L\"a\""],
        );
        all(
            ValueTone::Number,
            &[
                "0", "-12", "+1", "3.14", "1e-9", "0x7ffe01", "1_000", "48u64", "2.5f32", "12n",
                "7L",
            ],
        );
        all(
            ValueTone::Word,
            &["true", "None", "nil", " undefined ", "NaN"],
        );
        all(
            ValueTone::Plain,
            &[
                "",
                "10 files",
                "1.2.3",
                "0x",
                "0x12 \"a\"",
                "{…}",
                "Orders { total: 1 }",
                "bytes",
                "-",
                "12:40",
                "(3) [1, 2, 3]",
            ],
        );
    }

    #[test]
    fn a_value_stays_in_its_line() {
        assert_eq!(in_line("a\r\nb\nc\td"), "a⏎b⏎c d");
        assert!(matches!(in_line("as it is"), Cow::Borrowed(_)));
        let long = "ж".repeat(LONGEST + 1);
        assert_eq!(in_line(&long).chars().count(), LONGEST + 1);
        assert!(in_line(&long).ends_with('…'));
        assert!(matches!(in_line(&long[2..]), Cow::Borrowed(_)));
    }
}
