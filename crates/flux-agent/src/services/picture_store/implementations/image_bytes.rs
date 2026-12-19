use std::borrow::Cow;
use std::sync::Arc;

use crate::services::picture_store::ImageBytes;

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
