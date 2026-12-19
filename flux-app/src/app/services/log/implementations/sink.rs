use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::Path;
use std::sync::Mutex;
use std::time::SystemTime;

use crate::app::services::log::{
    KEEP_LOGS, KEEP_SECOND, KEEP_SECOND_RUNS, LOCK, MAIN_STEM, Sink, header_line, lock,
    prune_second_logs, rotate,
};

impl Sink {
    /// Takes the folder's `flux.log` if no other Flux has it (the older logs move one step), or
    /// `flux-<pid>.log`; stderr that goes nowhere goes into it.
    pub(in crate::app::services::log) fn open(dir: &Path) -> io::Result<Sink> {
        let mut sink = Sink::open_in(dir)?;
        if flux_platform::process::stderr_unread()
            && flux_platform::process::redirect_stderr(&lock(&sink.file))
        {
            sink.stderr = true;
            sink.echo = false;
        }
        Ok(sink)
    }

    /// [`Sink::open`] without touching stderr: the records go to the log and to stderr.
    pub(in crate::app::services::log) fn open_in(dir: &Path) -> io::Result<Sink> {
        fs::create_dir_all(dir)?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join(LOCK))?;
        // An exclusive lock that doesn't wait (`flock`, `LockFileEx`).
        let owner = lock.try_lock().is_ok();
        let (stem, keep) = if owner {
            rotate(dir, MAIN_STEM, KEEP_LOGS);
            (MAIN_STEM.to_string(), KEEP_LOGS)
        } else {
            prune_second_logs(dir, KEEP_SECOND_RUNS);
            (format!("{MAIN_STEM}-{}", std::process::id()), KEEP_SECOND)
        };
        let path = dir.join(format!("{stem}.log"));
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        Ok(Sink {
            dir: dir.to_path_buf(),
            path,
            stem,
            keep,
            file: Mutex::new(file),
            stderr: false,
            echo: true,
            lock: owner.then_some(lock),
        })
    }

    /// Past `max` bytes the log moves on to a new file (the older ones one step down), with the
    /// header again. Whether it did.
    pub(in crate::app::services::log) fn move_on_past(&self, max: u64) -> bool {
        let mut file = lock(&self.file);
        if file.metadata().map_or(0, |metadata| metadata.len()) <= max {
            return false;
        }
        rotate(&self.dir, &self.stem, self.keep);
        let Ok(next) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
        else {
            return false;
        };
        if self.stderr {
            flux_platform::process::redirect_stderr(&next);
        }
        *file = next;
        let line = header_line(
            SystemTime::now(),
            &format!(
                "the log went past {} MB: it goes on here, the earlier part is {}.1.log",
                max / (1024 * 1024),
                self.stem
            ),
        );
        let _ = file.write_all(line.as_bytes());
        true
    }
}
