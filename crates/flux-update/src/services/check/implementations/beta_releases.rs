use serde::Deserialize;

use crate::manifest::ASSET;
use crate::services::check::{CheckError, MAX_JSON};
use crate::version::Version;
use crate::{REPOSITORY, http};

/// The Beta channel: the `latest.json` of the newest published release, a beta or not.
pub(in crate::services::check) fn newest_asset_url() -> Result<String, CheckError> {
    let url = format!("https://api.github.com/repos/{REPOSITORY}/releases?per_page=20");
    let bytes = http::read(&url, MAX_JSON, Some("application/vnd.github+json"))?;
    match newest_asset(&bytes).map_err(CheckError::Server)? {
        Some((_, url)) => Ok(url),
        None => Err(CheckError::Server(
            "No release of Flux with updates has been published yet".into(),
        )),
    }
}

/// From the API's list of releases: the newest version among published ones (not drafts) that
/// have a `latest.json`, with that asset's URL.
fn newest_asset(releases: &[u8]) -> Result<Option<(Version, String)>, String> {
    #[derive(Deserialize)]
    struct GitHubRelease {
        tag_name: String,
        #[serde(default)]
        draft: bool,
        #[serde(default)]
        assets: Vec<Asset>,
    }
    #[derive(Deserialize)]
    struct Asset {
        name: String,
        browser_download_url: String,
    }
    let releases: Vec<GitHubRelease> = serde_json::from_slice(releases)
        .map_err(|err| format!("GitHub's list of releases can't be read: {err}"))?;
    Ok(releases
        .into_iter()
        .filter(|release| !release.draft)
        .filter_map(|release| {
            let tag = release
                .tag_name
                .strip_prefix('v')
                .unwrap_or(&release.tag_name);
            let version = Version::parse(tag).ok()?;
            let asset = release
                .assets
                .into_iter()
                .find(|asset| asset.name == ASSET)?;
            Some((version, asset.browser_download_url))
        })
        .max_by(|a, b| a.0.cmp_precedence(&b.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RELEASES: &str = r#"[
      {"tag_name": "v0.3.0-beta.1", "draft": true, "prerelease": true,
       "assets": [{"name": "latest.json", "browser_download_url": "https://x/draft.json"}]},
      {"tag_name": "v0.2.0-beta.2", "draft": false, "prerelease": true,
       "assets": [{"name": "Flux.zip", "browser_download_url": "https://x/zip"},
                  {"name": "latest.json", "browser_download_url": "https://x/b2.json"}]},
      {"tag_name": "v0.2.0-beta.3", "draft": false, "prerelease": true,
       "assets": [{"name": "Flux.zip", "browser_download_url": "https://x/no-manifest"}]},
      {"tag_name": "v0.1.0", "draft": false, "prerelease": false,
       "assets": [{"name": "latest.json", "browser_download_url": "https://x/s.json"}]},
      {"tag_name": "nightly", "assets": [{"name": "latest.json", "browser_download_url": "n"}]}
    ]"#;

    #[test]
    fn beta_takes_the_newest_published_with_a_manifest() {
        let (version, url) = newest_asset(RELEASES.as_bytes()).unwrap().unwrap();
        assert_eq!(version.to_string(), "0.2.0-beta.2");
        assert_eq!(url, "https://x/b2.json");
    }

    #[test]
    fn beta_takes_a_newer_stable() {
        let json = r#"[
          {"tag_name": "v0.2.0", "assets": [{"name": "latest.json", "browser_download_url": "s"}]},
          {"tag_name": "v0.2.0-beta.9", "prerelease": true,
           "assets": [{"name": "latest.json", "browser_download_url": "b"}]}
        ]"#;
        let (version, url) = newest_asset(json.as_bytes()).unwrap().unwrap();
        assert_eq!((version.to_string().as_str(), url.as_str()), ("0.2.0", "s"));
        assert_eq!(newest_asset(b"[]").unwrap(), None);
        assert!(newest_asset(b"{\"message\":\"Not Found\"}").is_err());
    }
}
