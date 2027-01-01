//! Downloads, with the system's `curl`.

use std::fs;
use std::path::Path;
use std::process::Command;

use flux_platform::process::Background;

use crate::services::install::{Finished, Installer, OFFLINE};

/// All a server is told about who downloads.
const USER_AGENT: &str = concat!("Flux/", env!("CARGO_PKG_VERSION"));

/// Nothing Flux installs is near this size.
const MAX_BYTES: &str = "2147483648";

/// The file of a download has nowhere to be written.
const NOT_WRITTEN: &str = "Can't save the download. Check the free disk space and try again";

impl Installer<'_> {
    /// Downloads `url` to `to`, reporting the share done (by the file's size so far) and stopping
    /// on cancel.
    pub(in crate::services::install) fn download(
        &self,
        url: &str,
        to: &Path,
        label: &str,
        size: Option<u64>,
    ) -> Result<(), String> {
        self.report(label, Some(0.));
        let size = size.or_else(|| self.content_length(url));
        let mut command = self.curl(url);
        command
            .args(["-f", "--retry", "2", "--max-filesize", MAX_BYTES])
            // A download that stands for a minute isn't going anywhere.
            .args(["--speed-limit", "100", "--speed-time", "60"])
            .arg("-o")
            .arg(to);
        let report = || {
            let done = fs::metadata(to).map_or(0, |m| m.len());
            if let Some(size) = size.filter(|&size| size > 0) {
                self.report(label, Some((done as f32 / size as f32).min(1.)));
            }
            Ok(())
        };
        downloaded(self.watch(&mut command, "Download", report)?).map(|_| ())
    }

    /// The size of what `url` serves (after redirects), if the server says.
    fn content_length(&self, url: &str) -> Option<u64> {
        let answer = self.headers(url, true).ok()?;
        // The last one: the headers of every redirect come first.
        header(&answer, "content-length")?.parse().ok()
    }

    /// Where the latest release of `repo` is: the page GitHub leads to, without its API and the
    /// API's limit of requests.
    pub(in crate::services::install) fn latest_tag(&self, repo: &str) -> Result<String, String> {
        let page = format!("{}/{repo}/releases/latest", self.sources.github);
        let answer = self.headers(&page, false)?;
        header(&answer, "location")
            .and_then(|place| place.rsplit_once("/releases/tag/"))
            .map(|(_, tag)| percent_encoding::percent_decode_str(tag).decode_utf8_lossy())
            .filter(|tag| !tag.is_empty())
            .map(|tag| tag.into_owned())
            .ok_or_else(|| format!("No release of {repo} on GitHub"))
    }

    fn headers(&self, url: &str, follow: bool) -> Result<String, String> {
        let mut command = self.curl(url);
        command.args(["-I", "--max-time", "30"]);
        if !follow {
            command.arg("--no-location");
        }
        Ok(downloaded(self.watch(&mut command, "Download", || Ok(()))?)?.text())
    }

    /// A small text resource (release info, checksums, Node.js index).
    pub(in crate::services::install) fn fetch(&self, url: &str) -> Result<String, String> {
        let mut command = self.fetching(url);
        Ok(downloaded(self.watch(&mut command, "Download", || Ok(()))?)?.text())
    }

    /// Without `--compressed`: a curl that is built without zlib, as in older Windows, takes it for
    /// an error.
    fn fetching(&self, url: &str) -> Command {
        let mut command = self.curl(url);
        command
            .args(["-f", "--retry", "2", "--max-time", "60"])
            .args(["-H", "Accept: application/vnd.github+json, */*"]);
        command
    }

    fn curl(&self, url: &str) -> Command {
        // The fixtures of the tests are files.
        let protocols = match self.sources.github_api.starts_with("file:") {
            true => "=file",
            false => "=https",
        };
        let mut command = Command::new("curl");
        command
            .background()
            .args(["-L", "-sS", "--connect-timeout", "20", "-A", USER_AGENT])
            .args(["--proto", protocols, "--proto-redir", protocols])
            .args(["--url", url]);
        command
    }
}

fn header<'a>(answer: &'a str, name: &str) -> Option<&'a str> {
    answer.lines().rev().find_map(|line| {
        let (own, value) = line.split_once(':')?;
        (own.trim().eq_ignore_ascii_case(name)).then(|| value.trim())
    })
}

/// `Err` in words that say what to do about it.
fn downloaded(curl: Finished) -> Result<Finished, String> {
    match curl.status.code() {
        // No such host, no connection, a time limit, a connection that broke.
        Some(5 | 6 | 7 | 28 | 35 | 52 | 55 | 56) => Err(OFFLINE.into()),
        Some(23) => Err(NOT_WRITTEN.into()),
        _ => curl.check("Download"),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicBool;

    use super::*;
    use crate::services::install::Sources;

    #[test]
    fn curl_is_asked_for_nothing_it_may_be_built_without() {
        let installer = Installer {
            dir: std::path::PathBuf::new(),
            sources: Sources::default(),
            progress: &|_| {},
            cancel: &AtomicBool::new(false),
        };
        let command = installer.fetching("https://example.com");
        let args: Vec<_> = command.get_args().collect();
        for optional in ["--compressed", "--http2", "--http3", "--brotli"] {
            assert!(!args.contains(&optional.as_ref()), "{optional}");
        }
        assert!(args.contains(&"=https".as_ref()));
    }
}
