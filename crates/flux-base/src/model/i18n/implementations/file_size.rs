//! Sizes of files in words.

use crate::model::i18n::{Lang, lang, tr};

/// A file's size as people write it: "830 B", "24.6 KB", "640 MB" (1 KB = 1024 B), with a comma in
/// Russian.
pub fn file_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024. && unit + 1 < UNITS.len() {
        size /= 1024.;
        unit += 1;
    }
    format!("{} {}", number(size, lang()), tr(UNITS[unit]))
}

/// One decimal while it says something: not in a whole number, not from a hundred on.
fn number(size: f64, lang: Lang) -> String {
    let digits = if size < 100. { 1 } else { 0 };
    let number = format!("{size:.digits$}");
    let number = number.strip_suffix(".0").unwrap_or(&number);
    match lang {
        Lang::En => number.to_string(),
        Lang::Ru => number.replace('.', ","),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_as_people_write_them() {
        assert_eq!(file_size(830), "830 B");
        assert_eq!(file_size(12 * 1024), "12 KB");
        assert_eq!(file_size(25_190), "24.6 KB");
        assert_eq!(file_size(3 * 1024 * 1024 / 2), "1.5 MB");
        assert_eq!(file_size(640 << 20), "640 MB");
        assert_eq!(number(24.6, Lang::Ru), "24,6");
    }
}
