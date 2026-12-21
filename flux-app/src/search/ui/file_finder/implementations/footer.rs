use flux_search::MAX_FILES;

use crate::i18n::{trf, trn};

/// "12 of 345 files"; if the walk hit the limit, "12 of 100000+ files".
pub(in crate::search::ui::file_finder) fn footer_text(
    matched: usize,
    total: usize,
    truncated: bool,
) -> String {
    if truncated {
        return trf("{0} of {1}+ files", &[&matched, &total.max(MAX_FILES)]);
    }
    format!("{matched} {}", trn(total, "of {n} file", "of {n} files"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn footer_counts_files() {
        assert_eq!(footer_text(3, 53, false), "3 of 53 files");
        assert_eq!(footer_text(0, 0, false), "0 of 0 files");
        assert_eq!(
            footer_text(10, MAX_FILES, true),
            format!("10 of {MAX_FILES}+ files")
        );
    }
}
