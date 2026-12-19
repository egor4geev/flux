use crate::model::manifest::{Manifest, Platform, head, platform_key};

/// The format of `latest.json` this Flux reads.
pub const FORMAT: u32 = 1;

/// The name of the manifest's asset in a release.
pub const ASSET: &str = "latest.json";

impl Manifest {
    /// Reads `latest.json`; a newer `format` is an error ("update Flux by hand").
    pub fn parse(bytes: &[u8]) -> Result<Manifest, String> {
        if let Some((format, version)) = head(bytes)
            && format > FORMAT
        {
            let release = version
                .map(|v| format!("Flux {v}"))
                .unwrap_or("The release".into());
            return Err(format!(
                "{release} is described in format {format} of {ASSET}; this Flux reads format \
                 {FORMAT}: download it from the release page"
            ));
        }
        serde_json::from_slice(bytes).map_err(|err| format!("{ASSET} can't be read: {err}"))
    }

    /// This Mac's files, if the release has them.
    pub fn platform(&self) -> Option<&Platform> {
        self.platforms.get(&platform_key())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::version::{Channel, Version};
    use std::collections::BTreeMap;

    pub(crate) fn sample() -> Manifest {
        let mut platforms = BTreeMap::new();
        platforms.insert(
            "macos-aarch64".to_string(),
            Platform {
                url: "https://example.com/Flux-0.2.0-macos-aarch64.zip".into(),
                size: 3,
                sha256: "ab".repeat(32),
                signature: "c2ln".into(),
                installer: Some("https://example.com/Flux-0.2.0-macos-aarch64.dmg".into()),
            },
        );
        Manifest {
            format: FORMAT,
            version: Version::parse("0.2.0-beta.1").unwrap(),
            channel: Channel::Beta,
            date: "2026-10-20".into(),
            notes: "## Fixed\n- things".into(),
            notes_url: Some("https://github.com/egor4geev/flux/releases/tag/v0.2.0-beta.1".into()),
            platforms,
        }
    }

    #[test]
    fn round_trip() {
        let manifest = sample();
        let json = serde_json::to_vec_pretty(&manifest).unwrap();
        assert_eq!(Manifest::parse(&json).unwrap(), manifest);
        let text = String::from_utf8(json).unwrap();
        assert!(text.contains("\"version\": \"0.2.0-beta.1\""), "{text}");
        assert!(text.contains("\"channel\": \"beta\""), "{text}");
    }

    #[test]
    fn unknown_keys_and_missing_optionals() {
        let json = br#"{"format":1,"version":"0.1.0","channel":"stable","date":"2026-10-20",
            "future":{"x":1},"platforms":{"macos-x86_64":{"url":"u","size":1,"sha256":"s",
            "signature":"g","delta":"d"}}}"#;
        let manifest = Manifest::parse(json).unwrap();
        assert_eq!(manifest.notes, "");
        assert_eq!(manifest.notes_url, None);
        assert_eq!(manifest.platforms["macos-x86_64"].installer, None);
    }

    #[test]
    fn newer_format() {
        let json = br#"{"format":2,"version":"1.0.0","whatever":true}"#;
        let err = Manifest::parse(json).unwrap_err();
        assert!(
            err.contains("Flux 1.0.0") && err.contains("format 2"),
            "{err}"
        );
        assert_eq!(
            head(json),
            Some((2, Some(Version::parse("1.0.0").unwrap())))
        );
        assert!(Manifest::parse(b"{nope").is_err());
    }

    #[test]
    fn this_platform() {
        let key = platform_key();
        assert!(key.contains('-'));
        let manifest = sample();
        assert_eq!(manifest.platform().is_some(), key == "macos-aarch64");
    }
}
