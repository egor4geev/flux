use crate::i18n::{tr, trf};

/// "640 MB"; under 10 MB with a decimal: "4.2 MB". Megabytes as the system's monitor counts them
/// (1 MB = 1024 KB).
pub fn size_label(bytes: u64) -> String {
    let megabytes = bytes as f64 / (1024. * 1024.);
    let number = if megabytes < 10. {
        format!("{megabytes:.1}")
    } else {
        format!("{megabytes:.0}")
    };
    trf("{0} MB", &[&number])
}

/// The name Save to File… suggests: "Flux memory report 2026-12-17.txt".
pub(in crate::app::ui::memory_settings) fn file_name(
    (year, month, day): (i64, u32, u32),
) -> String {
    format!(
        "{} {year:04}-{month:02}-{day:02}.txt",
        tr("Flux memory report")
    )
}

/// Today's local date.
pub(in crate::app::ui::memory_settings) fn today() -> (i64, u32, u32) {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64);
    let local = seconds + i64::from(flux_platform::time::local_utc_offset(seconds));
    let (year, month, day, ..) = flux_platform::time::civil(local);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_whole_megabytes_from_ten_on() {
        assert_eq!(size_label(0), "0.0 MB");
        assert_eq!(size_label(300 << 10), "0.3 MB");
        assert_eq!(size_label((42 << 20) / 10), "4.2 MB");
        assert_eq!(size_label(10 << 20), "10 MB");
        assert_eq!(size_label((640 << 20) + (700 << 10)), "641 MB");
        assert_eq!(size_label(1500 << 20), "1500 MB");
    }

    #[test]
    fn the_file_is_named_by_the_date() {
        assert_eq!(
            file_name((2026, 12, 7)),
            "Flux memory report 2026-12-07.txt"
        );
    }
}
