use std::io::Read;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Instant;

use crate::services::host::process::{CHUNK, Capture, MAX_OUTPUT};

impl Capture {
    pub(in crate::services::host::process) fn start(
        pipe: Option<impl Read + Send + 'static>,
    ) -> Capture {
        let output = Arc::new(Mutex::new((Vec::new(), false)));
        let Some(mut pipe) = pipe else {
            return Capture { output, done: None };
        };
        let (done_tx, done) = mpsc::channel();
        let shared = output.clone();
        thread::spawn(move || {
            let mut buffer = vec![0; CHUNK];
            loop {
                match pipe.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(read) => {
                        let mut output = shared.lock().unwrap();
                        let room = MAX_OUTPUT.saturating_sub(output.0.len());
                        output.0.extend_from_slice(&buffer[..read.min(room)]);
                        output.1 |= read > room;
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            }
            let _ = done_tx.send(());
        });
        Capture {
            output,
            done: Some(done),
        }
    }

    /// What was read by `until` (the pipe's end, normally), and whether some was dropped.
    pub(in crate::services::host::process) fn finish(self, until: Instant) -> (Vec<u8>, bool) {
        if let Some(done) = &self.done {
            let _ = done.recv_timeout(until.saturating_duration_since(Instant::now()));
        }
        std::mem::take(&mut *self.output.lock().unwrap())
    }
}
