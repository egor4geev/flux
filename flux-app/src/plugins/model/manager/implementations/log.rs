use std::time::{SystemTime, UNIX_EPOCH};

/// "14:03:27" in the local time zone.
pub(in crate::plugins) fn clock(time: SystemTime) -> String {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64);
    let local = (seconds + crate::git::log::local_offset(seconds)).rem_euclid(86_400);
    format!(
        "{:02}:{:02}:{:02}",
        local / 3600,
        local % 3600 / 60,
        local % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_clamps_times_before_the_epoch() {
        assert_eq!(
            clock(UNIX_EPOCH - std::time::Duration::from_secs(1)),
            clock(UNIX_EPOCH)
        );
        assert_eq!(clock(UNIX_EPOCH).len(), 8);
    }
}
