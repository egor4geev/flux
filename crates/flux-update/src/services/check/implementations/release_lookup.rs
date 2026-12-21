use crate::api::Release;
use crate::manifest::{self, ASSET, FORMAT, Manifest};
use crate::services::check::{CheckError, newest_asset_url};
use crate::version::{Channel, Version, current_version, is_newer};
use crate::{REPOSITORY, http};

/// The largest `latest.json` (or list of releases) Flux reads.
pub(in crate::services::check) const MAX_JSON: u64 = 8 * 1024 * 1024;

/// The newest release of `channel`. Blocks.
pub fn latest(channel: Channel) -> Result<Release, CheckError> {
    let url = match feed() {
        Some(url) => url,
        None => match channel {
            Channel::Stable => {
                format!("https://github.com/{REPOSITORY}/releases/latest/download/{ASSET}")
            }
            Channel::Beta => newest_asset_url()?,
        },
    };
    let bytes = http::read(&url, MAX_JSON, None)?;
    let manifest = parse(&bytes)?;
    Ok(release_of(manifest, &current_version()))
}

/// `FLUX_UPDATE_FEED`: a `latest.json` read instead of GitHub's (a bare path counts as `file://`).
fn feed() -> Option<String> {
    let feed = std::env::var("FLUX_UPDATE_FEED").ok()?;
    let feed = feed.trim();
    if feed.is_empty() {
        return None;
    }
    if feed.starts_with('/') {
        return Some(format!("file://{feed}"));
    }
    Some(feed.to_string())
}

/// Reads `latest.json`: a newer format is [`CheckError::UnsupportedFormat`].
fn parse(bytes: &[u8]) -> Result<Manifest, CheckError> {
    if let Some((format, version)) = manifest::head(bytes)
        && format > FORMAT
    {
        return Err(CheckError::UnsupportedFormat { version });
    }
    Manifest::parse(bytes).map_err(CheckError::Server)
}

fn release_of(manifest: Manifest, current: &Version) -> Release {
    let is_update = is_newer(&manifest.version, current) && manifest.platform().is_some();
    Release {
        manifest,
        is_update,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_or_not() {
        let mut manifest = crate::manifest::tests::sample();
        manifest.platforms.insert(
            crate::platform_key(),
            manifest.platforms["macos-aarch64"].clone(),
        );
        let older = Version::parse("0.1.0").unwrap();
        let same = manifest.version.clone();
        assert!(release_of(manifest.clone(), &older).is_update);
        assert!(!release_of(manifest.clone(), &same).is_update);
        manifest.platforms.clear();
        assert!(!release_of(manifest, &older).is_update);
    }

    #[test]
    fn newer_format_is_unsupported() {
        let err = parse(br#"{"format": 7, "version": "2.0.0"}"#).unwrap_err();
        assert_eq!(
            err,
            CheckError::UnsupportedFormat {
                version: Some(Version::parse("2.0.0").unwrap())
            }
        );
        assert!(err.to_string().contains("Flux 2.0.0"));
        assert!(matches!(parse(b"oops"), Err(CheckError::Server(_))));
    }

    #[test]
    fn feed_file() {
        let dir = crate::download::tests::temp_dir("feed");
        let path = dir.join("latest.json");
        let manifest = crate::manifest::tests::sample();
        std::fs::write(&path, serde_json::to_vec(&manifest).unwrap()).unwrap();
        let bytes = http::read(&format!("file://{}", path.display()), MAX_JSON, None).unwrap();
        assert_eq!(parse(&bytes).unwrap(), manifest);
    }

    /// GitHub itself: `cargo test -p flux-update -- --ignored live --nocapture`.
    #[test]
    #[ignore = "network"]
    fn live() {
        for channel in [Channel::Stable, Channel::Beta] {
            match latest(channel) {
                Ok(release) => println!(
                    "{channel:?}: {} {}",
                    release.manifest.version, release.is_update
                ),
                Err(err) => {
                    println!("{channel:?}: {err}");
                    assert!(!matches!(err, CheckError::Offline(_)), "{err}");
                }
            }
        }
    }
}
