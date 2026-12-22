//! The `system` interface: opening files and links, the time zone.

use crate::api::bindings::flux::plugin::system;
use crate::runtime::{State, WindowCall};

impl system::Host for State {
    fn open_file(&mut self, path: String) -> Result<(), String> {
        let path = file_to_open(path)?;
        self.host.tell(WindowCall::OpenFile {
            path,
            reveal: false,
        });
        Ok(())
    }

    fn show_file(&mut self, path: String) -> Result<(), String> {
        let path = file_to_open(path)?;
        self.host.tell(WindowCall::OpenFile { path, reveal: true });
        Ok(())
    }

    fn open_url(&mut self, url: String) -> Result<(), String> {
        let scheme = url
            .split_once(':')
            .map(|(scheme, _)| scheme.to_ascii_lowercase());
        match scheme.as_deref() {
            Some("http" | "https" | "mailto") => {
                self.host.tell(WindowCall::OpenUrl(url));
                Ok(())
            }
            _ => Err(format!(
                "Only http, https and mailto links open in the browser: {url}"
            )),
        }
    }

    fn copy_text(&mut self, text: String) {
        self.host.tell(WindowCall::CopyText(text));
    }

    fn home_dir(&mut self) -> String {
        flux_platform::paths::home()
            .map(|home| home.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    fn utc_offset(&mut self, at: i64) -> i32 {
        local_utc_offset(at)
    }

    fn time_zone(&mut self) -> String {
        local_time_zone()
    }

    fn open_settings(&mut self) {
        self.host.tell(WindowCall::OpenSettings);
    }
}

/// A file `system.open-file` and `show-file` may hand to Flux: an absolute path without "..",
/// there. Whose it is (the plugin's data folder, a file the user gave the plugin) Flux checks.
fn file_to_open(path: String) -> Result<String, String> {
    let file = std::path::Path::new(&path);
    if !file.is_absolute()
        || file
            .components()
            .any(|component| matches!(component, std::path::Component::ParentDir))
    {
        return Err(format!("Not an absolute path without \"..\": {path}"));
    }
    if !file.exists() {
        return Err(format!("No such file: {path}"));
    }
    Ok(path)
}

/// How far local time is ahead of UTC at `at` (seconds since 1970), by the system's rules.
pub(crate) fn local_utc_offset(at: i64) -> i32 {
    flux_platform::time::local_utc_offset(at)
}

/// The IANA name of the local time zone: `TZ`, else the target of `/etc/localtime`
/// (`…/zoneinfo/Europe/Moscow`); "UTC" when neither says.
pub(crate) fn local_time_zone() -> String {
    if let Ok(tz) = std::env::var("TZ") {
        let tz = tz.trim_start_matches(':');
        if !tz.is_empty() && !tz.starts_with('/') {
            return tz.to_string();
        }
    }
    std::fs::read_link("/etc/localtime")
        .ok()
        .and_then(|target| {
            let target = target.to_string_lossy().into_owned();
            target
                .split_once("zoneinfo/")
                .map(|(_, name)| name.to_string())
        })
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "UTC".to_string())
}
