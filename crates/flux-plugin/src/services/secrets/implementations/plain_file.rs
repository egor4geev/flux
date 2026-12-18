//! The store kept as a plain file where the system has no protection for it.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use crate::services::secrets::Secrets;

/// Reads and changes the plain secrets file under a lock (the plugins' threads share it).
pub(in crate::services::secrets) fn with_plain_file<T>(
    file: &Path,
    change: impl FnOnce(&mut Secrets) -> T,
) -> Result<T, String> {
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut secrets: Secrets = match fs::read(file) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|err| err.to_string())?,
        Err(err) if err.kind() == ErrorKind::NotFound => Secrets::new(),
        Err(err) => return Err(err.to_string()),
    };
    let before = secrets.clone();
    let result = change(&mut secrets);
    if secrets != before {
        let text = serde_json::to_vec_pretty(&secrets).map_err(|err| err.to_string())?;
        fs::write(file, text).map_err(|err| err.to_string())?;
    }
    Ok(result)
}
