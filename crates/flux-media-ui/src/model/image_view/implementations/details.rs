use flux_base::i18n::{file_size, trf};

/// What there is to say of a picture, piece by piece: its size, the file's (or the bytes'), the
/// format — "1280 × 800 px", "245 KB", "PNG".
pub fn details(natural: Option<(f32, f32)>, bytes: u64, format: &str) -> Vec<String> {
    let size = natural.map(|(width, height)| {
        trf(
            "{0} × {1} px",
            &[
                &format!("{}", width.round()),
                &format!("{}", height.round()),
            ],
        )
    });
    let bytes = (bytes > 0).then(|| file_size(bytes));
    let format = (!format.is_empty()).then(|| format.to_string());
    size.into_iter().chain(bytes).chain(format).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picture_details_omit_missing_fields() {
        assert!(details(None, 0, "").is_empty());
        assert_eq!(details(None, 830, ""), ["830 B"]);
        assert_eq!(
            details(Some((12.6, 8.)), 1024, "PNG"),
            ["13 × 8 px", "1 KB", "PNG"]
        );
    }
}
