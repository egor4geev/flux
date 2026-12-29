use crate::model::validation::parse_uuid_v4;
use crate::services::storage::{StorageError, TelemetryStore};
use rusqlite::params;

pub(super) fn normalize(raw: &str) -> Result<String, StorageError> {
    let id = raw.to_ascii_lowercase();
    if let Some(full) = parse_uuid_v4(&id) {
        return Ok(full);
    }
    if let Some((a, b)) = id.strip_prefix("flx-").and_then(|s| s.split_once('-')) {
        if a.len() == 4 && b.len() == 4 && a.bytes().chain(b.bytes()).all(|c| c.is_ascii_hexdigit())
        {
            return Ok(id);
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        "expected UUID v4 or flx-xxxx-xxxx",
    )
    .into())
}

impl TelemetryStore {
    pub fn add_exclusion(&self, id: &str, note: &str) -> Result<(), StorageError> {
        self.conn
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .execute(
                "INSERT OR REPLACE INTO excluded_installs VALUES (?,?,unixepoch())",
                params![normalize(id)?, note],
            )?;
        Ok(())
    }
    pub fn remove_exclusion(&self, id: &str) -> Result<(), StorageError> {
        self.conn
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .execute(
                "DELETE FROM excluded_installs WHERE lower(pattern)=?",
                [normalize(id)?],
            )?;
        Ok(())
    }
    pub fn exclusions(&self) -> Result<Vec<(String, String)>, StorageError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt =
            conn.prepare("SELECT pattern,note FROM excluded_installs ORDER BY pattern")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
