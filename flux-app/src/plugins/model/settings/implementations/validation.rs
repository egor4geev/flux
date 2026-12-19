use gpui::SharedString;

use crate::i18n::{tr, trf};

/// A secret that couldn't be read, as a line under its field.
pub(in crate::plugins) fn read_error(error: &str) -> SharedString {
    trf("Couldn't read: {0}", &[&error]).into()
}

/// A secret that couldn't be saved, as a line under its field.
pub(in crate::plugins) fn save_error(error: &str) -> SharedString {
    trf("Couldn't save: {0}", &[&error]).into()
}

/// A number field's text as a value: an error tells what's wrong.
pub(in crate::plugins) fn parse_integer(
    text: &str,
    min: Option<i64>,
    max: Option<i64>,
) -> Result<i64, SharedString> {
    let range_error = || -> SharedString {
        match (min, max) {
            (Some(min), Some(max)) => trf("From {0} to {1}", &[&min, &max]).into(),
            (Some(min), None) => trf("At least {0}", &[&min]).into(),
            (None, Some(max)) => trf("At most {0}", &[&max]).into(),
            (None, None) => tr("A whole number").into(),
        }
    };
    let value: i64 = text
        .trim()
        .parse()
        .map_err(|_| SharedString::from(tr("A whole number")))?;
    if min.is_some_and(|min| value < min) || max.is_some_and(|max| value > max) {
        return Err(range_error());
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_errors_identify_the_operation() {
        assert_eq!(read_error("locked").as_str(), "Couldn't read: locked");
        assert_eq!(save_error("locked").as_str(), "Couldn't save: locked");
    }

    #[test]
    fn numbers_are_checked_against_their_range() {
        assert_eq!(parse_integer(" 42 ", None, None), Ok(42));
        assert_eq!(parse_integer("-3", Some(-5), Some(5)), Ok(-3));
        assert_eq!(
            parse_integer("x", None, None),
            Err(SharedString::from("A whole number"))
        );
        assert_eq!(
            parse_integer("9", Some(1), Some(5)),
            Err(SharedString::from("From 1 to 5"))
        );
        assert_eq!(
            parse_integer("0", Some(1), None),
            Err(SharedString::from("At least 1"))
        );
    }
}
