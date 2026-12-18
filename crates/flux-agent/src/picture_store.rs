//! The encoded bytes of the pictures in agents' transcripts (release 0.9.0, step «heap»): a
//! screenshot pasted into a message, a picture a tool read. A restored chat used to keep every
//! picture's PNG/JPEG in memory (≈ 0.32 MB per MB of a transcript); now each one is written once
//! to a content-addressed cache on disk (`<caches>/transcript-pictures/<hash>.<ext>`) and the
//! chat keeps a small handle ([`ImageBytes::Spilled`]) that reads the bytes back when a thumbnail
//! is decoded, the picture is opened, copied, saved or sent again.
//!
//! The cache is set up by the app at start ([`set_spill_dir`]): until then (tests, the MCP
//! bridge) pictures stay in memory. It is trimmed there, oldest first, to [`SPILL_BUDGET`]; a
//! picture found again is touched, so the pictures of chats in use stay. A picture whose file
//! went missing (cleaned by hand) reads as empty: its thumbnail isn't shown.

use std::borrow::Cow;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::SystemTime;

use base64::Engine as _;

/// What the cache may take on disk; the oldest pictures go at the next start beyond it.
pub const SPILL_BUDGET: u64 = 512 * 1024 * 1024;

static SPILL_DIR: OnceLock<PathBuf> = OnceLock::new();
/// Bytes of pictures held in memory by [`ImageBytes::Inline`] handles made by [`from_base64`]
/// because the cache wasn't there or couldn't be written (the memory report).
static INLINE_BYTES: AtomicU64 = AtomicU64::new(0);

/// A picture's encoded bytes: in memory, or in the cache on disk.
#[derive(Clone, PartialEq, Eq)]
pub enum ImageBytes {
    Inline(Arc<[u8]>),
    Spilled(Arc<Spilled>),
}

/// A picture in the cache: its file and size.
#[derive(Debug, PartialEq, Eq)]
pub struct Spilled {
    pub path: PathBuf,
    pub len: usize,
}

impl ImageBytes {
    /// The encoded size, wherever the bytes are.
    pub fn len(&self) -> usize {
        match self {
            ImageBytes::Inline(bytes) => bytes.len(),
            ImageBytes::Spilled(spilled) => spilled.len,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// What the handle holds in memory (0 for a picture in the cache).
    pub fn resident(&self) -> usize {
        match self {
            ImageBytes::Inline(bytes) => bytes.len(),
            ImageBytes::Spilled(_) => 0,
        }
    }

    /// The bytes: borrowed when in memory, read from the cache otherwise (empty if the file is
    /// gone). Reads the disk — off the window's thread for big pictures where possible.
    pub fn load(&self) -> Cow<'_, [u8]> {
        match self {
            ImageBytes::Inline(bytes) => Cow::Borrowed(bytes),
            ImageBytes::Spilled(spilled) => {
                Cow::Owned(std::fs::read(&spilled.path).unwrap_or_default())
            }
        }
    }

    /// The bytes as an owned vector (see [`ImageBytes::load`]).
    pub fn to_vec(&self) -> Vec<u8> {
        self.load().into_owned()
    }
}

impl Default for ImageBytes {
    fn default() -> Self {
        ImageBytes::Inline(Arc::from(Vec::new()))
    }
}

impl From<Vec<u8>> for ImageBytes {
    fn from(bytes: Vec<u8>) -> Self {
        ImageBytes::Inline(Arc::from(bytes))
    }
}

impl std::fmt::Debug for ImageBytes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImageBytes::Inline(bytes) => write!(f, "Inline({} bytes)", bytes.len()),
            ImageBytes::Spilled(spilled) => write!(f, "Spilled({} bytes)", spilled.len),
        }
    }
}

/// Sets the cache up (once, at start) and trims it to [`SPILL_BUDGET`], oldest first.
pub fn set_spill_dir(dir: PathBuf) {
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    trim(&dir, SPILL_BUDGET);
    let _ = SPILL_DIR.set(dir);
}

/// Bytes of transcript pictures held in memory because the cache wasn't available.
pub fn inline_bytes() -> u64 {
    INLINE_BYTES.load(Ordering::Relaxed)
}

/// A transcript picture from its base64 text: written to the cache (once — a picture already
/// there isn't decoded again) and returned as a handle; in memory without a cache.
pub fn from_base64(media_type: &str, base64_text: &str) -> Option<ImageBytes> {
    if let Some(dir) = SPILL_DIR.get() {
        let path = dir.join(format!("{}.{}", key(base64_text), extension(media_type)));
        if let Ok(meta) = std::fs::metadata(&path)
            && meta.len() > 0
        {
            touch(&path);
            return Some(spilled(path, meta.len() as usize));
        }
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(base64_text)
            .ok()?;
        if write(&path, &bytes) {
            return Some(spilled(path, bytes.len()));
        }
        INLINE_BYTES.fetch_add(bytes.len() as u64, Ordering::Relaxed);
        return Some(bytes.into());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(base64_text)
        .ok()?;
    Some(bytes.into())
}

/// A transcript picture already decoded (another agent's format): written to the cache, kept in
/// memory without one.
pub fn from_bytes(media_type: &str, bytes: Vec<u8>) -> ImageBytes {
    let Some(dir) = SPILL_DIR.get() else {
        return bytes.into();
    };
    let path = dir.join(format!("{}.{}", key(&bytes), extension(media_type)));
    if std::fs::metadata(&path).is_ok_and(|meta| meta.len() == bytes.len() as u64) {
        touch(&path);
        return spilled(path, bytes.len());
    }
    if write(&path, &bytes) {
        return spilled(path, bytes.len());
    }
    INLINE_BYTES.fetch_add(bytes.len() as u64, Ordering::Relaxed);
    bytes.into()
}

/// A picture in a file of its own (an agent saved it): read when needed, not held.
pub fn from_file(path: PathBuf, len: usize) -> ImageBytes {
    spilled(path, len)
}

fn spilled(path: PathBuf, len: usize) -> ImageBytes {
    ImageBytes::Spilled(Arc::new(Spilled { path, len }))
}

/// 128 bits of the text: two SipHash passes with different seeds.
fn key<T: Hash + ?Sized>(text: &T) -> String {
    let mut first = std::hash::DefaultHasher::new();
    text.hash(&mut first);
    let mut second = std::hash::DefaultHasher::new();
    0x5eed_u32.hash(&mut second);
    text.hash(&mut second);
    format!("{:016x}{:016x}", first.finish(), second.finish())
}

fn extension(media_type: &str) -> &'static str {
    match media_type.trim().to_ascii_lowercase().as_str() {
        "image/png" => "png",
        "image/jpeg" | "image/jpg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        _ => "bin",
    }
}

/// Written whole or not at all: a temporary file renamed into place.
fn write(path: &Path, bytes: &[u8]) -> bool {
    let temp = path.with_extension(format!("tmp{}", std::process::id()));
    if std::fs::write(&temp, bytes).is_err() {
        let _ = std::fs::remove_file(&temp);
        return false;
    }
    if std::fs::rename(&temp, path).is_err() {
        let _ = std::fs::remove_file(&temp);
        return false;
    }
    true
}

fn touch(path: &Path) {
    if let Ok(file) = std::fs::File::options().append(true).open(path) {
        let _ = file.set_modified(SystemTime::now());
    }
}

/// Removes the oldest pictures until the cache fits `budget` (and stray temporary files).
fn trim(dir: &Path, budget: u64) {
    let mut files: Vec<(SystemTime, u64, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            meta.is_file()
                .then(|| Some((meta.modified().ok()?, meta.len(), entry.path())))?
        })
        .collect();
    files.retain(|(_, _, path)| {
        let temporary = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.starts_with("tmp"));
        if temporary {
            let _ = std::fs::remove_file(path);
        }
        !temporary
    });
    let mut total: u64 = files.iter().map(|(_, len, _)| len).sum();
    if total <= budget {
        return;
    }
    files.sort();
    for (_, len, path) in &files {
        if total <= budget {
            break;
        }
        if std::fs::remove_file(path).is_ok() {
            total -= len;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_stable_and_distinct() {
        assert_eq!(key("abc"), key("abc"));
        assert_ne!(key("abc"), key("abd"));
        assert_eq!(key("abc").len(), 32);
    }

    #[test]
    fn trim_removes_the_oldest_first() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("old.png");
        let new = dir.path().join("new.png");
        std::fs::write(&old, vec![0u8; 600]).unwrap();
        std::fs::write(&new, vec![0u8; 600]).unwrap();
        let file = std::fs::File::options().append(true).open(&old).unwrap();
        file.set_modified(SystemTime::UNIX_EPOCH).unwrap();
        std::fs::write(dir.path().join("x.tmp42"), b"x").unwrap();
        trim(dir.path(), 1000);
        assert!(!old.exists());
        assert!(new.exists());
        assert!(!dir.path().join("x.tmp42").exists());
    }

    #[test]
    fn inline_without_a_cache() {
        let bytes = from_base64("image/png", "AQID").unwrap();
        assert_eq!(&*bytes.load(), &[1, 2, 3]);
        assert_eq!(bytes.resident(), 3);
    }
}
