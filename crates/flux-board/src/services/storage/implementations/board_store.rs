use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use crate::model::implementations::board_text::search_text;
use crate::services::storage::{BoardStore, Manifest};
use crate::{
    BoardSnapshotLoader, BoardSource, Document, SavedBoardSummary, SnapshotBytes, SnapshotRequest,
    StoredBoard,
};

use super::files::{self, invalid};
use super::manifest::{CURRENT, check_id, revision};
use super::snapshot;

impl BoardStore {
    /// The host supplies a private root, independent of any project or chat directory.
    /// All gallery IDs use lowercase, hyphenated UUIDs. Chat-local IDs never form paths.
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn list(&self) -> io::Result<Vec<SavedBoardSummary>> {
        Ok(self
            .list_with_sources()?
            .into_iter()
            .map(|(summary, _)| summary)
            .collect())
    }

    /// Skips uncommitted and broken manifests. Neither documents nor thumbnails are opened.
    pub fn list_with_sources(&self) -> io::Result<Vec<(SavedBoardSummary, BoardSource)>> {
        let _lock = files::lock(&self.root, false)?;
        let mut boards = Vec::new();
        for entry in fs::read_dir(&self.root)? {
            let Ok(entry) = entry else { continue };
            let name = entry.file_name();
            if let Some(id) = name.to_str()
                && check_id(id).is_ok()
                && let Ok(manifest) = Manifest::read(&entry.path(), id)
            {
                boards.push((manifest.summary, manifest.source));
            }
        }
        boards.sort_unstable_by(|(a, _), (b, _)| {
            b.saved_at_unix
                .cmp(&a.saved_at_unix)
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(boards)
    }

    pub fn load_board(&self, id: &str) -> io::Result<StoredBoard> {
        check_id(id)?;
        let dir = self.root.join(id);
        let lock = files::lock(&self.root, false)?;
        let manifest = Manifest::read(&dir, id)?;
        let rev = manifest.revision;
        let html = files::read_exact(&dir.join(format!("{rev:016x}.html")), manifest.html_bytes)?;
        let data = files::read_exact(&dir.join(format!("{rev:016x}.data")), manifest.data_bytes)?;
        drop(lock);
        let html = String::from_utf8(html).map_err(|_| invalid("Invalid board HTML encoding"))?;
        let document = Document::new(html, serde_json::from_slice(&data)?).map_err(invalid)?;
        Ok(StoredBoard {
            summary: manifest.summary,
            source: manifest.source,
            document,
        })
    }

    /// Upsert one complete revision. A missing capture invalidates any previous snapshot.
    pub fn save(
        &self,
        board: StoredBoard,
        png: Option<Arc<[u8]>>,
    ) -> io::Result<SavedBoardSummary> {
        self.write_board(board, png).map(|(summary, _)| summary)
    }

    /// Commit the document first. Never hold the file lock while waiting for the web view.
    pub fn save_with_pending_preview(
        &self,
        board: StoredBoard,
        preview: impl FnOnce() -> Option<Arc<[u8]>>,
    ) -> io::Result<()> {
        let (summary, rev) = self.write_board(board, None)?;
        if let Some(bytes) = preview() {
            // An optional image can't change the successful result of the document save.
            let _ = self.add_preview(&summary.id, rev, &bytes);
        }
        Ok(())
    }

    fn add_preview(&self, id: &str, rev: u64, bytes: &[u8]) -> io::Result<()> {
        let size = snapshot::dimensions(bytes, true)?;
        let _lock = files::lock(&self.root, true)?;
        let dir = self.root.join(id);
        let mut current = Manifest::read(&dir, id)?;
        if current.revision != rev || current.png_bytes.is_some() {
            return Ok(());
        }
        let path = dir.join(format!("{rev:016x}.png"));
        files::write_new(&path, bytes)?;
        current.summary.aspect_size = Some(size);
        current.png_bytes = Some(bytes.len());
        current.summary.snapshot_key = Some(format!("{id}-{rev:016x}"));
        if let Err(e) = current.publish(&dir) {
            let _ = fs::remove_file(path);
            return Err(e);
        }
        Ok(())
    }

    fn write_board(
        &self,
        board: StoredBoard,
        png: Option<Arc<[u8]>>,
    ) -> io::Result<(SavedBoardSummary, u64)> {
        let StoredBoard {
            mut summary,
            source,
            document,
        } = board;
        check_id(&summary.id)?;
        let rev = revision();
        let data = serde_json::to_vec(document.data())?;
        let html = document.html().as_bytes();
        summary.search_text = search_text(&document);
        summary.snapshot_key = png.as_ref().map(|_| format!("{}-{rev:016x}", summary.id));
        if let Some(bytes) = &png {
            summary.aspect_size = Some(snapshot::dimensions(bytes, true)?);
        }
        let mut manifest = Manifest {
            version: 1,
            revision: rev,
            source,
            summary,
            html_bytes: html.len(),
            data_bytes: data.len(),
            png_bytes: png.as_ref().map(|bytes| bytes.len()),
        };
        let id = &manifest.summary.id;
        manifest.validate(id)?;
        let dir = self.root.join(id);
        let _lock = files::lock(&self.root, true)?;
        files::directory(&dir, true)?;
        if let Ok(old) = Manifest::read(&dir, id) {
            manifest.summary.opened_at_unix = manifest
                .summary
                .opened_at_unix
                .max(old.summary.opened_at_unix);
        }

        // All writes are create-new. On failure remove only files we created, never the
        // previously published revision, even on a name collision.
        let mut staged = Vec::new();
        let result = (|| {
            for (ext, bytes) in [
                ("html", Some(html)),
                ("data", Some(data.as_slice())),
                ("png", png.as_deref()),
            ] {
                if let Some(bytes) = bytes {
                    let path = dir.join(format!("{rev:016x}.{ext}"));
                    files::write_new(&path, bytes)?;
                    staged.push(path);
                }
            }
            manifest.publish(&dir)
        })();
        if let Err(e) = result {
            for path in staged {
                let _ = fs::remove_file(path);
            }
            return Err(e);
        }
        // Cleanup is best effort after commit. A later save or deletion will retry it.
        let _ = files::prune(&dir, Some(rev));
        Ok((manifest.summary, rev))
    }

    pub fn rename(&self, id: &str, title: &str) -> io::Result<()> {
        self.edit(id, |entry| entry.summary.title = title.trim().to_owned())
    }

    pub fn set_shared(&self, id: &str, shared: bool) -> io::Result<()> {
        self.edit(id, |entry| {
            entry.summary.project_path = (!shared).then(|| entry.source.project.clone());
        })
    }

    pub fn mark_opened(&self, id: &str, now: i64) -> io::Result<()> {
        self.edit(id, |entry| {
            entry.summary.opened_at_unix = entry.summary.opened_at_unix.max(Some(now));
        })
    }

    fn edit(&self, id: &str, change: impl FnOnce(&mut Manifest)) -> io::Result<()> {
        check_id(id)?;
        let _lock = files::lock(&self.root, true)?;
        let dir = self.root.join(id);
        let mut entry = Manifest::read(&dir, id)?;
        change(&mut entry);
        entry.publish(&dir)
    }

    /// A damaged board can be deleted without parsing its manifest or document.
    pub fn delete(&self, id: &str) -> io::Result<()> {
        check_id(id)?;
        let _lock = files::lock(&self.root, true)?;
        let dir = self.root.join(id);
        files::directory(&dir, false)?;
        match fs::remove_file(dir.join(CURRENT)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            result => result?,
        }
        files::prune(&dir, None)?;
        fs::remove_dir(dir)
    }
}

impl BoardSnapshotLoader for BoardStore {
    fn load(&self, request: &SnapshotRequest) -> Option<SnapshotBytes> {
        let id = &request.board_id;
        check_id(id).ok()?;
        let dir = self.root.join(id);
        let lock = files::lock(&self.root, false).ok()?;
        let entry = Manifest::read(&dir, id).ok()?;
        if entry.summary.snapshot_key.as_ref()? != &request.snapshot_key {
            return None;
        }
        let path = dir.join(format!("{:016x}.png", entry.revision));
        let bytes = files::read_exact(&path, entry.png_bytes?).ok()?;
        drop(lock);
        if snapshot::dimensions(&bytes, false).ok()? != entry.summary.aspect_size? {
            return None;
        }
        Some(SnapshotBytes {
            bytes: bytes.into(),
            media_type: "image/png".into(),
        })
    }
}
