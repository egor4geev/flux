use std::path::Path;

use crate::manifest::{Manifest, ManifestError};
use crate::services::catalog::{IndexEntry, IndexLanguage, best_claim};

impl IndexEntry {
    /// The package's manifest.
    pub fn parse_manifest(&self) -> Result<Manifest, ManifestError> {
        Manifest::parse(&self.manifest)
    }

    /// Flux runs this plugin's API version.
    pub fn compatible(&self) -> bool {
        crate::supports_api(&self.api)
    }

    /// A string of the plugin (its name, its description) in `language` ("ru"); the English text
    /// when the plugin has no translation.
    pub fn translate<'a>(&'a self, language: &str, text: &'a str) -> &'a str {
        self.locales
            .get(language)
            .and_then(|strings| strings.get(text))
            .map_or(text, String::as_str)
    }

    /// The language this plugin adds for `path`, if any: by the exact file name first, then by a
    /// pattern of names (the longest wins), then by the extension (in any case).
    pub fn language_for(&self, path: &Path) -> Option<&IndexLanguage> {
        best_claim(self, path).map(|(_, language)| language)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{
        CANCELLED, Category, INDEX_FORMAT, Index, cache_dir, cached_for, compare_versions,
        download, fetch, is_newer, sha256_hex, suggest, suggestion_kind, updates,
    };
    use crate::tests::temp_dir;
    use std::cmp::Ordering as Order;
    use std::collections::BTreeMap;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    fn entry(id: &str, version: &str) -> IndexEntry {
        IndexEntry {
            id: id.into(),
            name: id.into(),
            version: version.into(),
            api: crate::API_VERSION.into(),
            description: String::new(),
            authors: Vec::new(),
            repository: None,
            categories: vec![Category::Languages],
            manifest: format!(
                "id = \"{id}\"\nname = \"{id}\"\nversion = \"{version}\"\napi = \"{}\"\n",
                crate::API_VERSION
            ),
            download: String::new(),
            sha256: String::new(),
            size: 0,
            icon_svg: None,
            readme: None,
            languages: Vec::new(),
            themes: Vec::new(),
            icon_themes: Vec::new(),
            updated: None,
            locales: BTreeMap::new(),
        }
    }

    fn language(id: &str, extensions: &[&str], file_names: &[&str]) -> IndexLanguage {
        IndexLanguage {
            id: id.into(),
            name: id.into(),
            extensions: extensions.iter().map(|s| s.to_string()).collect(),
            file_names: file_names.iter().map(|s| s.to_string()).collect(),
            file_patterns: Vec::new(),
        }
    }

    #[test]
    fn versions_compare_as_semver() {
        assert!(is_newer("1.10.0", "1.9.2"));
        assert!(is_newer("0.2.0", "0.1.9"));
        assert!(is_newer("1.0.0", "1.0.0-beta.2"));
        assert!(is_newer("1.0.0-beta.11", "1.0.0-beta.2"));
        assert!(is_newer("1.0.0-beta", "1.0.0-alpha.9"));
        assert!(is_newer("1.0.0-alpha.1", "1.0.0-alpha"));
        assert!(is_newer("1.0.1", "v1.0.0"));
        assert!(is_newer("1.1", "1.0.9"));
        assert!(!is_newer("1.0.0", "1.0.0"));
        assert!(!is_newer("1.0.0+build.5", "1.0.0"));
        assert!(!is_newer("1.0", "1.0.0"));
        assert!(!is_newer("0.9.9", "1.0.0"));
        assert_eq!(compare_versions("2.0.0", "10.0.0"), Order::Less);
    }

    #[test]
    fn updates_are_newer_compatible_versions_of_installed_plugins() {
        let mut old_api = entry("flux.old", "2.0.0");
        old_api.api = "0.1".into();
        let index = Index {
            format: INDEX_FORMAT,
            generated: None,
            plugins: vec![
                entry("flux.rust", "0.2.0"),
                entry("flux.go", "0.1.0"),
                old_api,
                entry("flux.notinstalled", "9.9.9"),
            ],
        };
        let installed = [
            ("flux.rust".to_string(), "0.1.0".to_string()),
            ("flux.go".to_string(), "0.1.0".to_string()),
            ("flux.old".to_string(), "1.0.0".to_string()),
        ];
        let found: Vec<&str> = updates(&index, &installed)
            .iter()
            .map(|entry| entry.id.as_str())
            .collect();
        assert_eq!(found, ["flux.rust"]);
    }

    #[test]
    fn suggestions_by_file_name_then_extension() {
        let mut rust = entry("flux.rust", "0.1.0");
        rust.languages = vec![language("rust", &["rs"], &[])];
        let mut docker = entry("flux.dockerfile", "0.1.0");
        docker.languages = vec![language("dockerfile", &["dockerfile"], &["Dockerfile"])];
        let mut future = entry("flux.future", "0.1.0");
        future.api = "9.9".into();
        future.languages = vec![language("zig", &["zig"], &[])];
        let index = Index {
            format: INDEX_FORMAT,
            generated: None,
            plugins: vec![rust, docker, future],
        };
        let id = |path: &str| suggest(&index, Path::new(path)).map(|entry| entry.id.clone());
        assert_eq!(id("src/main.rs").as_deref(), Some("flux.rust"));
        assert_eq!(id("src/MAIN.RS").as_deref(), Some("flux.rust"));
        assert_eq!(id("build/Dockerfile").as_deref(), Some("flux.dockerfile"));
        assert_eq!(id("api.dockerfile").as_deref(), Some("flux.dockerfile"));
        assert_eq!(
            id("main.zig"),
            None,
            "an incompatible plugin isn't suggested"
        );
        assert_eq!(id("notes.txt"), None);
        let docker = index.plugin("flux.dockerfile").unwrap();
        assert_eq!(
            suggestion_kind(docker, Path::new("x/Dockerfile")).as_deref(),
            Some("Dockerfile")
        );
        assert_eq!(
            suggestion_kind(index.plugin("flux.rust").unwrap(), Path::new("a.RS")).as_deref(),
            Some("*.rs")
        );
        assert_eq!(
            docker
                .language_for(Path::new("Dockerfile"))
                .map(|l| l.id.as_str()),
            Some("dockerfile")
        );
    }

    #[test]
    fn suggestions_by_pattern_between_file_name_and_extension() {
        let mut dotenv = entry("flux.dotenv", "0.1.0");
        dotenv.languages = vec![IndexLanguage {
            file_patterns: vec![".env.*".into(), "*.env".into()],
            ..language("dotenv", &[], &[".env"])
        }];
        let mut local = entry("flux.local", "0.1.0");
        local.languages = vec![language("local", &["local"], &[])];
        let mut angular = entry("flux.angular", "0.1.0");
        angular.languages = vec![IndexLanguage {
            file_patterns: vec!["*.component.html".into()],
            ..language("angular", &[], &[])
        }];
        let mut html = entry("flux.html", "0.1.0");
        html.languages = vec![IndexLanguage {
            file_patterns: vec!["*.html".into()],
            ..language("html", &["html"], &[])
        }];
        let index = Index {
            format: INDEX_FORMAT,
            generated: None,
            plugins: vec![local, dotenv, html, angular],
        };
        let id = |path: &str| suggest(&index, Path::new(path)).map(|entry| entry.id.clone());
        // A pattern wins over an extension, a file name over a pattern.
        assert_eq!(id(".env.local").as_deref(), Some("flux.dotenv"));
        assert_eq!(id("prod.env").as_deref(), Some("flux.dotenv"));
        assert_eq!(id(".env").as_deref(), Some("flux.dotenv"));
        assert_eq!(id("notes.local").as_deref(), Some("flux.local"));
        // Of two patterns, the longer one.
        assert_eq!(id("app.component.html").as_deref(), Some("flux.angular"));
        assert_eq!(id("index.html").as_deref(), Some("flux.html"));
        let dotenv = index.plugin("flux.dotenv").unwrap();
        assert_eq!(
            suggestion_kind(dotenv, Path::new("app/.env.local")).as_deref(),
            Some(".env.*")
        );
        assert_eq!(
            suggestion_kind(dotenv, Path::new(".env")).as_deref(),
            Some(".env")
        );
        assert_eq!(
            dotenv
                .language_for(Path::new("x.env"))
                .map(|l| l.id.as_str()),
            Some("dotenv")
        );
        // An index without patterns reads as before.
        let old: IndexLanguage =
            serde_json::from_str(r#"{"id": "rust", "name": "Rust", "extensions": ["rs"]}"#)
                .unwrap();
        assert!(old.file_patterns.is_empty());
    }

    #[test]
    fn the_index_comes_from_a_file_and_is_cached() {
        let dir = temp_dir("catalog-file");
        let index = Index {
            format: INDEX_FORMAT,
            generated: Some("2026-10-10T12:00:00Z".into()),
            plugins: vec![entry("flux.rust", "0.1.0")],
        };
        let path = dir.join("my index.json");
        std::fs::write(&path, serde_json::to_vec(&index).unwrap()).unwrap();
        let url = format!("file://{}", path.display().to_string().replace(' ', "%20"));
        assert_eq!(fetch(&url).unwrap(), index);
        assert_eq!(cached_for(&url), Some(index.clone()));
        assert_eq!(cached_for("file:///elsewhere/index.json"), None);
        assert!(fetch("file:///no/such/index.json").is_err());
        std::fs::write(&path, b"{\"format\": 99, \"plugins\": []}").unwrap();
        assert!(fetch(&url).unwrap_err().contains("format 99"));
        assert!(fetch("ftp://example.com/index.json").is_err());
    }

    /// A one-shot HTTP server on 127.0.0.1 that answers every request with `body`, in pieces with
    /// a pause between them.
    fn serve(body: Vec<u8>, pieces: usize, pause: Duration) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else {
                    return;
                };
                let body = body.clone();
                std::thread::spawn(move || {
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    let mut line = String::new();
                    while reader.read_line(&mut line).is_ok() {
                        if line == "\r\n" || line.is_empty() {
                            break;
                        }
                        line.clear();
                    }
                    let head = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/gzip\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    if stream.write_all(head.as_bytes()).is_err() {
                        return;
                    }
                    let size = body.len().div_ceil(pieces.max(1)).max(1);
                    for piece in body.chunks(size) {
                        if stream.write_all(piece).is_err() || stream.flush().is_err() {
                            return;
                        }
                        std::thread::sleep(pause);
                    }
                });
            }
        });
        format!("http://{address}/package.tar.gz")
    }

    fn package(id: &str, bytes: &[u8], url: String) -> IndexEntry {
        let mut entry = entry(id, "1.0.0");
        entry.download = url;
        entry.sha256 = sha256_hex(bytes);
        entry.size = bytes.len() as u64;
        entry
    }

    #[test]
    fn a_package_is_downloaded_checked_and_kept() {
        let bytes: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let url = serve(bytes.clone(), 6, Duration::from_millis(5));
        let entry = package("test.download", &bytes, url);
        let mut seen = Vec::new();
        let path = download(&entry, &AtomicBool::new(false), &mut |done, total| {
            seen.push((done, total))
        })
        .unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert!(seen.len() >= 2, "{seen:?}");
        assert_eq!(seen.last(), Some(&(bytes.len() as u64, bytes.len() as u64)));
        // Already there with the right checksum: not downloaded again.
        let mut again = entry.clone();
        again.download = "http://127.0.0.1:9/nothing-listens".into();
        assert_eq!(
            download(&again, &AtomicBool::new(false), &mut |_, _| {}).unwrap(),
            path
        );
    }

    #[test]
    fn a_package_with_another_checksum_is_refused() {
        let bytes = b"not the package the catalog describes".to_vec();
        let url = serve(bytes.clone(), 1, Duration::ZERO);
        let mut entry = package("test.checksum", &bytes, url);
        entry.sha256 = sha256_hex(b"something else");
        let err = download(&entry, &AtomicBool::new(false), &mut |_, _| {}).unwrap_err();
        assert!(err.contains("checksum"), "{err}");
        let kept = cache_dir().join("packages/test.checksum-1.0.0.tar.gz");
        assert!(!kept.exists());
    }

    #[test]
    fn a_download_stops_when_cancelled() {
        let bytes: Vec<u8> = vec![7; 400_000];
        let url = serve(bytes.clone(), 40, Duration::from_millis(20));
        let entry = package("test.cancel", &bytes, url);
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let err = download(&entry, &cancel, &mut |done, _| {
            if done > 0 {
                flag.store(true, Ordering::Relaxed);
            }
        })
        .unwrap_err();
        assert_eq!(err, CANCELLED);
    }

    #[test]
    fn a_package_from_a_file() {
        let dir = temp_dir("catalog-package-file");
        let bytes = b"package bytes".to_vec();
        let path = dir.join("test.file-1.0.0.tar.gz");
        std::fs::write(&path, &bytes).unwrap();
        let entry = package("test.file", &bytes, format!("file://{}", path.display()));
        let downloaded = download(&entry, &AtomicBool::new(false), &mut |_, _| {}).unwrap();
        assert_eq!(std::fs::read(downloaded).unwrap(), bytes);
    }

    #[test]
    fn strings_are_translated_by_the_plugins_locales() {
        let mut entry = entry("flux.rust", "0.1.0");
        entry.description = "Rust support.".into();
        entry.locales.insert(
            "ru".into(),
            BTreeMap::from([("Rust support.".to_string(), "Поддержка Rust.".to_string())]),
        );
        assert_eq!(entry.translate("ru", "Rust support."), "Поддержка Rust.");
        assert_eq!(entry.translate("en", "Rust support."), "Rust support.");
        assert_eq!(entry.translate("ru", "Other"), "Other");
        let json = serde_json::to_string(&entry).unwrap();
        let back: IndexEntry = serde_json::from_str(&json).unwrap();
        assert_eq!(back, entry);
    }

    #[test]
    fn checksums_are_lowercase_hex() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
