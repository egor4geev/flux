use std::time::{Duration, Instant};

use futures::channel::mpsc::TryRecvError;

use crate::runtime::{HostCall, MessageKind};
use crate::tests::{Probe, palette};

const WAIT: Duration = Duration::from_secs(30);

impl Probe {
    /// The next message other than `Logged`.
    pub(in crate::services::tests) fn next(&mut self) -> MessageKind {
        let deadline = Instant::now() + WAIT;
        loop {
            match self.messages.try_recv() {
                Ok(message) => match message.kind {
                    MessageKind::Logged => continue,
                    kind => return kind,
                },
                Err(TryRecvError::Closed) => panic!("the instance's channel is closed"),
                Err(TryRecvError::Empty) if Instant::now() > deadline => {
                    panic!("no message in {WAIT:?}")
                }
                Err(TryRecvError::Empty) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
    }

    pub(in crate::services::tests) fn expect_started(&mut self) {
        match self.next() {
            MessageKind::Started => {}
            other => panic!("expected Started, got {other:?}"),
        }
    }

    /// The title of the next notification.
    pub(in crate::services::tests) fn notification(&mut self) -> String {
        match self.next() {
            MessageKind::Call(HostCall::Notify { notification, .. }) => notification.title,
            other => panic!("expected a notification, got {other:?}"),
        }
    }

    pub(in crate::services::tests) fn run(&mut self, command: &str) -> String {
        self.instance.run_command(command, palette());
        self.notification()
    }

    pub(in crate::services::tests) fn stopped(&mut self) -> (String, String) {
        match self.next() {
            MessageKind::Stopped { error, details } => (error, details),
            other => panic!("expected Stopped, got {other:?}"),
        }
    }

    pub(in crate::services::tests) fn log_text(&self) -> String {
        self.log
            .lines()
            .iter()
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }
}
