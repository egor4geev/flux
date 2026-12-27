use std::fs;
use std::hash::{BuildHasher, RandomState};
use std::io;
use std::path::{Component, Path};

use super::files::{self, invalid};
use super::snapshot::{MAX_PNG_BYTES, valid_size};
use crate::Document;
use crate::model::implementations::board_text::MAX_SEARCH_BYTES;
use crate::services::storage::Manifest;

pub(super) const CURRENT: &str = "manifest.json";
const MAX_METADATA: usize = 128 * 1024;
const MAX_DATA: usize = 256 * 1024;

// Lowercase canonical UUID spelling prevents aliases on case-insensitive filesystems.
pub(super) fn check_id(id: &str) -> io::Result<()> {
    if id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_digit() || (b'a'..=b'f').contains(&b),
        })
    {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid gallery UUID",
        ))
    }
}

fn valid_name(value: &str, max: usize) -> bool {
    value.len() <= max && !value.trim().is_empty() && !value.contains(char::is_control)
}

fn valid_identifier(value: &str) -> bool {
    valid_name(value, 512) && !value.contains(['/', '\\', ':']) && !matches!(value, "." | "..")
}

fn valid_project(project: &Path) -> bool {
    project.is_absolute()
        && !project
            .components()
            .any(|c| matches!(c, Component::ParentDir))
        && project
            .to_str()
            .is_some_and(|s| s.len() <= 16 * 1024 && !s.contains('\0'))
}

pub(super) fn revision() -> u64 {
    RandomState::new().hash_one(std::process::id())
}

impl Manifest {
    pub(super) fn read(dir: &Path, id: &str) -> io::Result<Self> {
        files::directory(dir, false)?;
        let bytes = files::read(&dir.join(CURRENT), MAX_METADATA)?;
        let entry: Self = serde_json::from_slice(&bytes)?;
        entry.validate(id)?;
        Ok(entry)
    }

    pub(super) fn validate(&self, id: &str) -> io::Result<()> {
        let s = &self.summary;
        let src = &self.source;
        let times = [Some(s.saved_at_unix), s.opened_at_unix, s.data_at_unix];
        if self.version != 1
            || s.id != id
            || !valid_name(&s.title, 512)
            || s.search_text.len() > MAX_SEARCH_BYTES
            || s.project_name.len() > 4096
            || s.agent_name.as_ref().is_some_and(|n| n.len() > 512)
            || s.agent_id.as_ref().is_some_and(|n| n != &src.agent_id)
            || s.chat_title.as_ref().is_some_and(|n| n.len() > 8192)
            || !times
                .into_iter()
                .flatten()
                .all(|t| (-62_135_596_800..=253_402_300_799).contains(&t))
        {
            return Err(invalid("Invalid gallery metadata"));
        }
        if !valid_project(&src.project)
            || s.project_path.as_ref().is_some_and(|p| p != &src.project)
            || !valid_identifier(&src.agent_id)
            || src
                .session_id
                .as_deref()
                .is_some_and(|id| !valid_identifier(id))
            || !valid_name(&src.board_id, 128)
        {
            return Err(invalid("Invalid board source"));
        }
        if !(1..=Document::MAX_HTML_BYTES).contains(&self.html_bytes)
            || !(1..=MAX_DATA).contains(&self.data_bytes)
            || self
                .png_bytes
                .is_some_and(|n| !(1..=MAX_PNG_BYTES).contains(&n))
            || s.snapshot_key
                != self
                    .png_bytes
                    .map(|_| format!("{id}-{:016x}", self.revision))
            || (self.png_bytes.is_some() && s.aspect_size.is_none())
            || s.aspect_size.is_some_and(|size| !valid_size(size))
        {
            return Err(invalid("Invalid gallery payload metadata"));
        }
        Ok(())
    }

    /// The rename is the only commit point for both new content and metadata-only edits.
    pub(super) fn publish(&self, dir: &Path) -> io::Result<()> {
        self.validate(&self.summary.id)?;
        let bytes = serde_json::to_vec(self)?;
        if bytes.len() > MAX_METADATA {
            return Err(invalid("Oversized gallery metadata"));
        }
        let temp = dir.join(format!("{:016x}.tmp", revision()));
        files::write_new(&temp, &bytes)?;
        if let Err(e) = fs::rename(&temp, dir.join(CURRENT)) {
            let _ = fs::remove_file(temp);
            return Err(e);
        }
        Ok(())
    }
}
