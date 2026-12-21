use std::collections::VecDeque;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::Poll;

use bytes::Bytes;
use wasmtime_wasi::cli::{IsTerminal, StdoutStream};
use wasmtime_wasi::p2::{OutputStream, Pollable, StreamResult};

use crate::log::{Level, PluginLog};
use crate::services::host::plugin_output::{LogSignal, LogStream, StreamInner};

/// The stderr lines kept for the story of a failed call.
const RECENT_LINES: usize = 40;

/// A line longer than this without a newline is logged as it is.
const MAX_PARTIAL: usize = 64 * 1024;

impl LogStream {
    pub fn new(level: Level, log: PluginLog, signal: Arc<LogSignal>) -> Self {
        LogStream(Arc::new(StreamInner {
            level,
            log,
            signal,
            partial: Mutex::new(Vec::new()),
            recent: Mutex::new(VecDeque::new()),
        }))
    }

    fn push(&self, bytes: &[u8]) {
        let mut partial = self.0.partial.lock().unwrap();
        partial.extend_from_slice(bytes);
        while let Some(newline) = partial.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = partial.drain(..=newline).collect();
            self.line(&line[..line.len() - 1]);
        }
        if partial.len() > MAX_PARTIAL {
            let line = std::mem::take(&mut *partial);
            self.line(&line);
        }
    }

    fn line(&self, bytes: &[u8]) {
        let text = String::from_utf8_lossy(bytes);
        let text = text.trim_end_matches('\r');
        if text.is_empty() {
            return;
        }
        self.0.log.write(self.0.level, text);
        let mut recent = self.0.recent.lock().unwrap();
        if recent.len() == RECENT_LINES {
            recent.pop_front();
        }
        recent.push_back(text.to_string());
        drop(recent);
        self.0.signal.logged();
    }

    /// Logs the bytes after the last newline: the call is over.
    pub fn flush_partial(&self) {
        let line = std::mem::take(&mut *self.0.partial.lock().unwrap());
        if !line.is_empty() {
            self.line(&line);
        }
    }

    /// A new call begins: forget the lines of the previous ones.
    pub fn clear_recent(&self) {
        self.0.recent.lock().unwrap().clear();
    }

    /// The lines of the current call.
    pub fn recent(&self) -> Vec<String> {
        self.0.recent.lock().unwrap().iter().cloned().collect()
    }
}

impl IsTerminal for LogStream {
    fn is_terminal(&self) -> bool {
        false
    }
}

impl StdoutStream for LogStream {
    fn p2_stream(&self) -> Box<dyn OutputStream> {
        Box::new(self.clone())
    }

    fn async_stream(&self) -> Box<dyn tokio::io::AsyncWrite + Send + Sync> {
        Box::new(self.clone())
    }
}

#[wasmtime_wasi::async_trait]
impl Pollable for LogStream {
    async fn ready(&mut self) {}
}

impl OutputStream for LogStream {
    fn write(&mut self, bytes: Bytes) -> StreamResult<()> {
        self.push(&bytes);
        Ok(())
    }

    fn flush(&mut self) -> StreamResult<()> {
        Ok(())
    }

    fn check_write(&mut self) -> StreamResult<usize> {
        Ok(MAX_PARTIAL)
    }
}

impl tokio::io::AsyncWrite for LogStream {
    fn poll_write(
        self: Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
        bytes: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        self.push(bytes);
        Poll::Ready(Ok(bytes.len()))
    }

    fn poll_flush(
        self: Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> Poll<std::io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(
        self: Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> Poll<std::io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}
