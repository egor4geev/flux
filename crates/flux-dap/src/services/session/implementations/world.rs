use super::super::{Peer, World};
use crate::api::*;
impl World {
    pub(in crate::services::session) fn number(&mut self) -> u64 {
        self.next += 1;
        self.next
    }
    pub(in crate::services::session) fn publish(&mut self, peer: &Peer) {
        self.names.insert(peer.id, peer.name.clone());
        self.threads
            .insert(peer.id, peer.threads.values().cloned().collect());
        self.thread_event()
    }
    pub(in crate::services::session) fn thread_event(&mut self) {
        let multiple = self
            .threads
            .iter()
            .filter(|(id, ts)| **id != 0 && !ts.is_empty())
            .count()
            > 1;
        let mut threads = vec![];
        for (id, group) in &self.threads {
            for mut thread in group.iter().cloned() {
                if multiple && *id != 0 {
                    thread.process = self.names.get(id).cloned()
                }
                threads.push(thread);
            }
        }
        self.stepping = self
            .stepping
            .filter(|id| threads.iter().any(|t| t.id == *id));
        self.events.push(DebugEvent::Threads(threads))
    }
    pub(in crate::services::session) fn status(&mut self) {
        if self.threads.values().flatten().any(|t| t.stop.is_some()) {
            self.paused();
        } else if !self.running {
            self.running = true;
            self.events.push(DebugEvent::Status(DebugStatus::Running))
        }
    }
    pub(in crate::services::session) fn paused(&mut self) {
        // A partial resume during a step is a thread update. Sending Paused here
        // would select a different thread before the step completes.
        if self.stepping.is_some_and(|id| {
            self.threads
                .values()
                .flatten()
                .any(|t| t.id == id && t.stop.is_none())
        }) {
            return;
        }
        self.running = false;
        self.events.push(DebugEvent::Status(DebugStatus::Paused))
    }
    pub(in crate::services::session) fn answer(&mut self, id: BreakpointId) {
        let answer = self
            .answers
            .iter()
            .filter(|((_, key), _)| *key == id)
            .map(|(_, v)| v)
            .max_by_key(|v| v.verified)
            .cloned()
            .unwrap_or_default();
        self.events.push(DebugEvent::Breakpoint { id, answer })
    }
    pub(in crate::services::session) fn error(&mut self, message: String) {
        self.events.push(DebugEvent::Output(DebugOutput {
            kind: OutputKind::Important,
            text: format!("{message}\n"),
            place: None,
            children: None,
        }))
    }
}
