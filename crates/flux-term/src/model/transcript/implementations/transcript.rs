use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};

use alacritty_terminal::vte::Parser;
use flux_platform::Printed;
use futures::channel::mpsc::{self, Receiver};

use crate::model::transcript::{PlainText, Record, Transcript};

impl Transcript {
    /// Keeps the last `limit` bytes of the text.
    pub fn new(limit: usize) -> Self {
        let text = PlainText {
            limit,
            ..PlainText::default()
        };
        Self(Arc::new(Mutex::new(Record {
            text,
            ..Record::default()
        })))
    }

    /// Another program begins to write.
    pub(crate) fn begin(&self) {
        let mut record = self.record();
        record.parser = Parser::new();
        record.text.begin();
    }

    pub(crate) fn write(&self, bytes: &[u8]) {
        self.record().write(bytes);
    }

    /// All that is kept. From now on it isn't written over: reading goes on from its end.
    pub fn read(&self) -> Printed {
        self.record().text.read()
    }

    /// Where the text ends now.
    pub fn end(&self) -> usize {
        self.record().text.end()
    }

    /// Says when more was printed; several times in a row may come as one.
    pub fn listen(&self) -> Receiver<()> {
        let (listener, changes) = mpsc::channel(0);
        self.record().listeners.push(listener);
        changes
    }

    fn record(&self) -> MutexGuard<'_, Record> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }
}

impl fmt::Debug for Transcript {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Transcript")
            .field("end", &self.end())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_waits_hears_of_more() {
        let transcript = Transcript::new(100);
        let mut changes = transcript.listen();
        assert!(changes.try_recv().is_err());
        transcript.write(b"one");
        transcript.write(b"two");
        transcript.write(b"three");
        assert_eq!(changes.try_recv(), Ok(()));
        assert_eq!(transcript.end(), 11);
        drop(changes);
        transcript.write(b"four");
        assert!(transcript.record().listeners.is_empty());
    }

    #[test]
    fn another_program_begins_on_its_own_line() {
        let transcript = Transcript::new(100);
        transcript.write(b"built\x1b[3");
        transcript.begin();
        transcript.write(b"1 runs\r\n");
        assert_eq!(transcript.read().text, "built\n1 runs\n");
    }
}
