use std::fs;

use crate::services::install::Helper;

/// A line in the user's `update.log`: what the new Flux does with its launch after
/// [`finish`](crate::install::folder::finish).
pub fn log_line(line: &str) {
    log(&Helper::user(), line);
}

/// A line in the update's log, as the macOS helper writes it.
pub(in crate::services::install::folder) fn log(helper: &Helper, line: &str) {
    use std::io::Write as _;
    if let Some(dir) = helper.log.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let Ok(mut file) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&helper.log)
    else {
        return;
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64);
    let local = now + i64::from(flux_platform::time::local_utc_offset(now));
    let (year, month, day, hour, minute, second) = flux_platform::time::civil(local);
    let _ = writeln!(
        file,
        "{year}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} {line}"
    );
}
