use std::fs::{self, File, Metadata, OpenOptions, TryLockError};
use std::io::{self, Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

pub(super) fn invalid(reason: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

fn check_entry(meta: &Metadata, directory: bool) -> io::Result<()> {
    #[cfg(unix)]
    if !directory && std::os::unix::fs::MetadataExt::nlink(meta) != 1 {
        return Err(invalid("Unexpected hard link in gallery"));
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE_POINT: u32 = 0x400;
        if meta.file_attributes() & REPARSE_POINT != 0 {
            return Err(invalid("Unexpected reparse point in gallery"));
        }
    }
    if (directory && !meta.is_dir()) || (!directory && !meta.is_file()) {
        return Err(invalid("Unexpected gallery entry type"));
    }
    Ok(())
}

pub(super) fn directory(path: &Path, create: bool) -> io::Result<()> {
    if create {
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.recursive(true).create(path)?;
    }
    check_entry(&path.symlink_metadata()?, true)
}

fn private_file() -> OpenOptions {
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.write(true);
    options
}

/// Separate opens of one persistent file coordinate clones, other windows and other processes.
/// Never rename or unlink this file. Closing the handle also releases the lock on process exit.
pub(super) fn lock(root: &Path, exclusive: bool) -> io::Result<File> {
    directory(root, true)?;
    let path = root.join(".gallery.lock");
    let file = match private_file().read(true).create_new(true).open(&path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            check_entry(&path.symlink_metadata()?, false)?;
            File::open(path)?
        }
        Err(e) => return Err(e),
    };
    let start = Instant::now();
    loop {
        let result = if exclusive {
            file.try_lock()
        } else {
            file.try_lock_shared()
        };
        match result {
            Ok(()) => return Ok(file),
            Err(TryLockError::Error(e)) => return Err(e),
            Err(TryLockError::WouldBlock) if start.elapsed() < Duration::from_secs(10) => {
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(TryLockError::WouldBlock) => return Err(io::ErrorKind::TimedOut.into()),
        }
    }
}

pub(super) fn read(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    let metadata = path.symlink_metadata()?;
    check_entry(&metadata, false)?;
    if metadata.len() > limit as u64 {
        return Err(invalid("Oversized gallery file"));
    }
    let file = File::open(path)?;
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != metadata.len() {
        return Err(invalid("Gallery file changed during read"));
    }
    Ok(bytes)
}

pub(super) fn read_exact(path: &Path, expected: usize) -> io::Result<Vec<u8>> {
    let bytes = read(path, expected)?;
    if bytes.len() != expected {
        return Err(invalid("Truncated gallery file"));
    }
    Ok(bytes)
}

pub(super) fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = private_file().create_new(true).open(path)?;
    let result = file.write_all(bytes).and_then(|()| file.sync_all());
    if result.is_err() {
        drop(file);
        let _ = fs::remove_file(path);
    }
    result
}

/// Under the write lock, also recover garbage from a previous interrupted save.
/// Never descend into unknown directories or follow links.
pub(super) fn prune(dir: &Path, keep: Option<u64>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some((revision, ext)) = name.to_str().and_then(|name| name.split_once('.')) else {
            continue;
        };
        if revision.len() == 16
            && revision.bytes().all(|b| b.is_ascii_hexdigit())
            && matches!(ext, "html" | "data" | "png" | "tmp")
            && (ext == "tmp" || u64::from_str_radix(revision, 16).ok() != keep)
        {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}
