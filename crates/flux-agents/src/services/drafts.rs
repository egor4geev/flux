//! The file of the messages being written (`agent-drafts.json`, next to the open sessions').

use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use crate::model::drafts::DraftBook;
use crate::services::history::{drafts_path, write};

/// The file is read, changed and written by one at a time.
static LOCK: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|error| error.into_inner())
}

/// The drafts as they are kept now; none in tests and scenarios without a file.
pub(crate) fn load() -> DraftBook {
    let _guard = lock();
    drafts_path().map(|file| read(&file)).unwrap_or_default()
}

/// Changes the kept drafts; an unchanged file isn't written. Errors go to stderr: the field works
/// on without the file.
pub(crate) fn change(edit: impl FnOnce(&mut DraftBook)) {
    let Some(file) = drafts_path() else {
        return;
    };
    let _guard = lock();
    let before = read(&file);
    let mut book = before.clone();
    edit(&mut book);
    if book != before
        && let Err(error) = write(&file, &book.serialize())
    {
        eprintln!("flux: {}: {error}", file.display());
    }
}

fn read(file: &Path) -> DraftBook {
    match std::fs::read_to_string(file) {
        Ok(text) => DraftBook::parse(&text),
        Err(error) => {
            if error.kind() != std::io::ErrorKind::NotFound {
                eprintln!("flux: {}: {error}", file.display());
            }
            DraftBook::default()
        }
    }
}
