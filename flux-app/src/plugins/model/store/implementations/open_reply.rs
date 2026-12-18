use flux_plugin::runtime::EditorReply;

use crate::i18n::trf;
use crate::plugins::model::store::OpenReply;

impl OpenReply {
    pub(in crate::plugins::model::store) fn send(mut self, answer: EditorReply) {
        if let Some(reply) = self.reply.take() {
            reply.send(answer).ok();
        }
    }
}

impl Drop for OpenReply {
    fn drop(&mut self) {
        if let Some(reply) = self.reply.take() {
            let error = trf("Couldn't open {0}", &[&self.path.display()]);
            reply.send(EditorReply::Opened(Err(error))).ok();
        }
    }
}
