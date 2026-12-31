use super::super::Batch;
use crate::api::*;
use std::time::{Duration, Instant};

const LIMIT: usize = 64 * 1024;
const INTERVAL: Duration = Duration::from_millis(50);
const MARKER: &str = "\n[Output dropped]\n";

impl Batch {
    pub(in crate::services::session) fn push(&mut self, event: DebugEvent) {
        if let DebugEvent::Output(output) = event {
            self.output(output);
            return;
        }
        self.urgent |= matches!(event, DebugEvent::Status(_));
        self.events.push(event);
        if self.urgent {
            self.flush()
        }
    }

    fn output(&mut self, mut output: DebugOutput) {
        let mut rest = output.text.as_str();
        loop {
            if self.dropped {
                self.send();
                if self.dropped {
                    return;
                }
            }
            if self.events.len() >= 4096 && !self.send() {
                self.mark_dropped();
                return;
            }
            let room = LIMIT - MARKER.len() - self.bytes;
            let n = rest.floor_char_boundary(room.min(rest.len()));
            if n > 0 || rest.is_empty() {
                self.bytes += n;
                let last = n == rest.len();
                if last && n == output.text.len() {
                    self.events.push(DebugEvent::Output(output));
                    return;
                }
                self.events.push(DebugEvent::Output(DebugOutput {
                    kind: output.kind,
                    text: rest[..n].into(),
                    place: output.place.clone(),
                    children: output.children.take(),
                }));
                if last {
                    return;
                }
                rest = &rest[n..];
            }
            if !self.send() {
                self.mark_dropped();
                return;
            }
        }
    }

    fn mark_dropped(&mut self) {
        self.dropped = true;
        self.events.push(DebugEvent::Output(DebugOutput {
            kind: OutputKind::Important,
            text: MARKER.into(),
            place: None,
            children: None,
        }));
    }
    pub(in crate::services::session) fn due(&self) -> Option<Instant> {
        (!self.events.is_empty()).then_some(self.sent + INTERVAL)
    }
    pub(in crate::services::session) fn flush(&mut self) {
        if !self.events.is_empty() && (self.urgent || self.sent.elapsed() >= INTERVAL) {
            self.send();
        }
    }

    fn send(&mut self) -> bool {
        self.sent = Instant::now();
        self.urgent = false;
        if let Err(err) = self.tx.try_send(std::mem::take(&mut self.events)) {
            if err.is_full() {
                self.events = err.into_inner()
            }
            return false;
        }
        self.bytes = 0;
        self.dropped = false;
        true
    }

    // A fresh futures sender owns a reserved slot even if the bounded queue is full.
    pub(in crate::services::session) fn finish(mut self, status: DebugStatus) {
        self.events.push(DebugEvent::Status(status));
        let _ = self.tx.clone().try_send(self.events);
    }
}
