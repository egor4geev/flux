use crate::i18n::trf;

/// Formats the picture details for both toolbars without a window.
pub(in crate::media) fn details(natural: Option<(f32, f32)>, bytes: u64, format: &str) -> String {
    let mut details: Vec<String> = Vec::new();
    if let Some((width, height)) = natural {
        details.push(trf(
            "{0} × {1} px",
            &[
                &format!("{}", width.round()),
                &format!("{}", height.round()),
            ],
        ));
    }
    if bytes > 0 {
        details.push(format_size(bytes));
    }
    if !format.is_empty() {
        details.push(format.to_string());
    }
    details.join(" · ")
}

/// "12 KB", "1.4 MB", "830 B".
fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.;
    let value = bytes as f64;
    if value < KB {
        trf("{0} B", &[&bytes.to_string()])
    } else if value < KB * KB {
        trf("{0} KB", &[&format!("{:.0}", value / KB)])
    } else {
        trf("{0} MB", &[&format!("{:.1}", value / KB / KB)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_short() {
        assert_eq!(format_size(830), "830 B");
        assert_eq!(format_size(12 * 1024), "12 KB");
        assert_eq!(format_size(3 * 1024 * 1024 / 2), "1.5 MB");
    }

    #[test]
    fn picture_details_omit_missing_fields() {
        assert_eq!(details(None, 0, ""), "");
        assert_eq!(details(None, 830, ""), "830 B");
        assert_eq!(
            details(Some((12.6, 8.)), 1024, "PNG"),
            "13 × 8 px · 1 KB · PNG"
        );
    }
}
