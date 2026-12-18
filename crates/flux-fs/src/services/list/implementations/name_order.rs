use std::cmp::Ordering;

/// Natural name order: case-insensitive (Cyrillic too, with "ё" next to "е"), numbers by value
/// (`file2` before `file10`). Names that are equal in this sense (`a1` and `a01`, `Readme` and
/// `README`) are ordered by bytes, so the order is total.
pub fn compare_names(a: &str, b: &str) -> Ordering {
    natural(a, b).then_with(|| a.cmp(b))
}

fn natural(a: &str, b: &str) -> Ordering {
    let (mut i, mut j) = (0, 0);
    loop {
        let (x, y) = match (a[i..].chars().next(), b[j..].chars().next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => (x, y),
        };
        let order = if x.is_ascii_digit() && y.is_ascii_digit() {
            let a_end = i + digits_len(&a[i..]);
            let b_end = j + digits_len(&b[j..]);
            let order = compare_numbers(&a[i..a_end], &b[j..b_end]);
            (i, j) = (a_end, b_end);
            order
        } else {
            (i, j) = (i + x.len_utf8(), j + y.len_utf8());
            fold(x).cmp(fold(y))
        };
        if order != Ordering::Equal {
            return order;
        }
    }
}

/// The character used for comparison: lowercase; "ё" is treated as "е" (otherwise "ёж" would sort
/// after "яблоко").
fn fold(c: char) -> impl Iterator<Item = char> {
    c.to_lowercase().map(|c| if c == 'ё' { 'е' } else { c })
}

fn digits_len(text: &str) -> usize {
    text.bytes().take_while(u8::is_ascii_digit).count()
}

/// Numbers made of digits of any length, without overflow: the length without leading zeros first,
/// then the digits.
fn compare_numbers(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.trim_start_matches('0'), b.trim_start_matches('0'));
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_compare_naturally() {
        let mut names = vec![
            "file10",
            "file2",
            "File1",
            "file1",
            "a01",
            "a1",
            "b",
            "B",
            "_x",
            ".env",
            "ёж",
            "Яблоко",
            "арбуз",
            "еда",
            "x9y",
            "x10y",
            "x9",
            "x",
        ];
        names.sort_by(|a, b| compare_names(a, b));
        assert_eq!(
            names,
            [
                ".env",
                "_x",
                "a01",
                "a1",
                "B",
                "b",
                "File1",
                "file1",
                "file2",
                "file10",
                "x",
                "x9",
                "x9y",
                "x10y",
                "арбуз",
                "еда",
                "ёж",
                "Яблоко"
            ]
        );
    }

    #[test]
    fn name_order_is_total() {
        use std::cmp::Ordering::{Equal, Greater, Less};
        assert_eq!(compare_names("a", "a"), Equal);
        assert_eq!(compare_names("a01", "a1"), Less);
        assert_eq!(compare_names("a1", "a01"), Greater);
        assert_eq!(compare_names("README", "readme"), Less);
        // Huge numbers do not overflow.
        assert_eq!(
            compare_names("v99999999999999999999999", "v100000000000000000000000"),
            Less
        );
        // Digits come before letters, as in Finder.
        assert_eq!(compare_names("1abc", "abc"), Less);
    }
}
