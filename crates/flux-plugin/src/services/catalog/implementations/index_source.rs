//! The catalog's index: where it comes from, reading it, the cached copy.

use std::path::PathBuf;

use crate::services::catalog::{Index, read_url};

/// The version of the index's format Flux reads.
pub const INDEX_FORMAT: u32 = 1;

/// Where Flux reads the index from, unless `FLUX_CATALOG_URL` says otherwise. The catalog
/// repository is published with the author's go-ahead (stage 8.3); until then a local index.
pub const DEFAULT_INDEX_URL: &str =
    "https://raw.githubusercontent.com/egor4geev/flux-plugins/main/index.json";

/// The largest index Flux reads.
const MAX_INDEX: u64 = 32 * 1024 * 1024;

/// The index Flux reads: `FLUX_CATALOG_URL`, otherwise [`DEFAULT_INDEX_URL`].
pub fn index_url() -> String {
    std::env::var("FLUX_CATALOG_URL")
        .ok()
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| DEFAULT_INDEX_URL.to_string())
}

/// Reads the index at `url` (`https://` or `file://`) and keeps it in the cache. Blocks: call it
/// off the UI thread.
pub fn fetch(url: &str) -> Result<Index, String> {
    let bytes = read_url(url, MAX_INDEX)?;
    let index = parse_index(&bytes)?;
    store_cache(url, &bytes);
    Ok(index)
}

/// Reads an index from its JSON.
pub fn parse_index(bytes: &[u8]) -> Result<Index, String> {
    let index: Index =
        serde_json::from_slice(bytes).map_err(|err| format!("The index can't be read: {err}"))?;
    if index.format > INDEX_FORMAT {
        return Err(format!(
            "The index is in format {}; this Flux reads format {INDEX_FORMAT}",
            index.format
        ));
    }
    Ok(index)
}

/// The index read last time from [`index_url`], from the cache; none before the first [`fetch`].
pub fn cached() -> Option<Index> {
    cached_for(&index_url())
}

/// The index read last time from `url`, from the cache.
pub fn cached_for(url: &str) -> Option<Index> {
    let dir = cache_dir();
    let source = std::fs::read_to_string(dir.join("index.url")).ok()?;
    if source.trim() != url {
        return None;
    }
    let bytes = std::fs::read(dir.join("index.json")).ok()?;
    parse_index(&bytes).ok()
}

/// Keeps the index just read, with the URL it came from (a cache of another URL isn't used).
fn store_cache(url: &str, bytes: &[u8]) {
    let dir = cache_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let temp = dir.join("index.json.flux-tmp");
    if std::fs::write(&temp, bytes).is_ok()
        && std::fs::rename(&temp, dir.join("index.json")).is_ok()
    {
        let _ = std::fs::write(dir.join("index.url"), url);
    }
}

/// The cache of the catalog: the last index and downloaded packages.
pub fn cache_dir() -> PathBuf {
    crate::paths::cache_dir().join("catalog")
}
