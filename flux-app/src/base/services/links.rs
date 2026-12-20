//! Web link recording for scenarios.

/// Records a URL on the UI thread and reports whether the scenario replaces opening the browser.
pub(in crate::base) fn record_scenario_url(url: &str) -> bool {
    if let Some(file) = std::env::var_os("FLUX_SCENARIO_OPEN_URL") {
        use std::io::Write as _;
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)
        {
            let _ = writeln!(file, "{url}");
        }
        return true;
    }
    false
}
