use std::fmt;

use crate::model::language::WasmModule;

impl WasmModule {
    /// The module in `path`, whose bytes are `bytes` now.
    pub fn file(path: std::path::PathBuf, bytes: &[u8]) -> Self {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::hash::DefaultHasher::new();
        bytes.hash(&mut hasher);
        WasmModule::File {
            path,
            len: bytes.len(),
            hash: hasher.finish(),
        }
    }

    /// The module's bytes (a file is read now).
    pub fn bytes(&self) -> Result<std::borrow::Cow<'_, [u8]>, String> {
        match self {
            WasmModule::Bytes(bytes) => Ok(std::borrow::Cow::Borrowed(bytes)),
            WasmModule::Static(bytes) => Ok(std::borrow::Cow::Borrowed(bytes)),
            WasmModule::File { path, .. } => std::fs::read(path)
                .map(std::borrow::Cow::Owned)
                .map_err(|err| format!("{}: {err}", path.display())),
        }
    }
}

impl fmt::Debug for WasmModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WasmModule::Bytes(bytes) => f.debug_tuple("Bytes").field(&bytes.len()).finish(),
            WasmModule::Static(bytes) => f.debug_tuple("Static").field(&bytes.len()).finish(),
            WasmModule::File { path, len, .. } => f
                .debug_struct("File")
                .field("path", path)
                .field("len", len)
                .finish(),
        }
    }
}
