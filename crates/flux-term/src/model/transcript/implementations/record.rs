use crate::model::transcript::Record;

impl Record {
    pub(in crate::model::transcript) fn write(&mut self, bytes: &[u8]) {
        self.parser.advance(&mut self.text, bytes);
        self.text.make_room();
        // One waiting word is enough: whoever hears it reads everything.
        self.listeners.retain_mut(|listener| {
            let sent = listener.try_send(());
            !sent.is_err_and(|error| error.is_disconnected())
        });
    }
}
