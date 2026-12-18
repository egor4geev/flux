//! Downloading a package: over HTTP or from a file, checked against its checksum, cancellable.

use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::services::catalog::{IndexEntry, cache_dir};

/// The largest package Flux downloads.
const MAX_PACKAGE: u64 = 512 * 1024 * 1024;

/// A download reads its body in pieces of this size, looking at the cancel flag between them.
const CHUNK: usize = 64 * 1024;

/// Downloads a plugin's package into the catalog's cache and checks its SHA-256; returns the
/// archive, ready for `install::inspect`. `progress` gets (bytes so far, all bytes); `cancel` stops
/// the download. A package already downloaded with the right checksum isn't downloaded again.
/// Blocks: call it off the UI thread.
pub fn download(
    entry: &IndexEntry,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<PathBuf, String> {
    let dir = cache_dir().join("packages");
    std::fs::create_dir_all(&dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    let file_name = format!(
        "{}-{}.tar.gz",
        safe_name(&entry.id),
        safe_name(&entry.version)
    );
    let target = dir.join(&file_name);
    let expected = entry.sha256.trim().to_ascii_lowercase();
    if let Ok(bytes) = std::fs::read(&target)
        && sha256_hex(&bytes) == expected
    {
        progress(bytes.len() as u64, bytes.len() as u64);
        return Ok(target);
    }
    let bytes = if let Some(path) = entry.download.strip_prefix("file://") {
        let bytes =
            std::fs::read(file_path(path)).map_err(|err| format!("{}: {err}", entry.download))?;
        progress(bytes.len() as u64, bytes.len() as u64);
        bytes
    } else {
        download_http(&entry.download, entry.size, cancel, progress)?
    };
    if cancel.load(Ordering::Relaxed) {
        return Err(CANCELLED.into());
    }
    let actual = sha256_hex(&bytes);
    if actual != expected {
        return Err(format!(
            "The package's checksum doesn't match the catalog's (SHA-256 {actual}, expected \
             {expected}): it wasn't installed"
        ));
    }
    let temp = dir.join(format!("{file_name}.flux-tmp"));
    std::fs::write(&temp, &bytes).map_err(|err| format!("{}: {err}", temp.display()))?;
    std::fs::rename(&temp, &target).map_err(|err| format!("{}: {err}", target.display()))?;
    Ok(target)
}

/// The error of a download stopped by its cancel flag.
pub const CANCELLED: &str = "Cancelled";

/// A file name made of an id or a version: no path separators.
fn safe_name(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c == '/' || c == '\\' || c == ':' {
                '_'
            } else {
                c
            }
        })
        .collect()
}

/// `file:///Users/me/x` → `/Users/me/x` (percent-escapes decoded).
fn file_path(rest: &str) -> PathBuf {
    let path = rest.strip_prefix("localhost").unwrap_or(rest);
    PathBuf::from(percent_decode(path))
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(byte) = u8::from_str_radix(&text[i + 1..i + 3], 16)
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Reads a whole `https://`, `http://` or `file://` URL, up to `limit` bytes.
pub(in crate::services::catalog) fn read_url(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    if let Some(path) = url.strip_prefix("file://") {
        let path = file_path(path);
        return std::fs::read(&path).map_err(|err| format!("{}: {err}", path.display()));
    }
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(format!("{url}: not an https:// or file:// address"));
    }
    let mut response = agent().get(url).call().map_err(|err| describe(url, err))?;
    response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(|err| describe(url, err))
}

/// Downloads `url`, telling the progress; stops when `cancel` is set.
fn download_http(
    url: &str,
    size: u64,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<Vec<u8>, String> {
    download_bytes(url, size, MAX_PACKAGE, cancel, progress)
}

/// Downloads `url` (`https://`, `http://`) up to `limit` bytes, telling the progress (bytes so
/// far, all bytes — `size` when the server doesn't say); stops when `cancel` is set. The plugins'
/// helpers come this way too.
pub(crate) fn download_bytes(
    url: &str,
    size: u64,
    limit: u64,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<Vec<u8>, String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(format!("{url}: not an https:// or file:// address"));
    }
    let mut response = agent().get(url).call().map_err(|err| describe(url, err))?;
    let total = response
        .headers()
        .get("content-length")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(size);
    let mut reader = response.body_mut().with_config().limit(limit).reader();
    let mut bytes = Vec::with_capacity(total.min(limit) as usize);
    let mut buffer = vec![0; CHUNK];
    progress(0, total);
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(CANCELLED.into());
        }
        let read = reader
            .read(&mut buffer)
            .map_err(|err| format!("{url}: {err}"))?;
        if read == 0 {
            break;
        }
        bytes.extend_from_slice(&buffer[..read]);
        progress(bytes.len() as u64, total.max(bytes.len() as u64));
    }
    Ok(bytes)
}

/// The client of the catalog: redirects followed (GitHub's downloads go to its storage), the
/// system's certificates (a company's root certificates work).
fn agent() -> Agent {
    Agent::config_builder()
        .user_agent(format!("Flux/{}", env!("CARGO_PKG_VERSION")))
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::Rustls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}

/// A failed request in plain words.
fn describe(url: &str, err: ureq::Error) -> String {
    match err {
        ureq::Error::StatusCode(status) => format!("{url}: the server answered {status}"),
        ureq::Error::HostNotFound => format!("{url}: the server wasn't found (offline?)"),
        ureq::Error::Timeout(_) => format!("{url}: timed out"),
        ureq::Error::BodyExceedsLimit(_) => format!("{url}: too large"),
        other => format!("{url}: {other}"),
    }
}

/// SHA-256 in lowercase hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, bytes);
    digest
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
