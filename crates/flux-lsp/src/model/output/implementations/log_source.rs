use lsp_types::MessageType;

use crate::model::output::LogSource;

impl LogSource {
    pub(in crate::model::output) fn label(self) -> &'static str {
        match self {
            LogSource::Stderr => "stderr",
            LogSource::Message(MessageType::ERROR) => "error",
            LogSource::Message(MessageType::WARNING) => "warning",
            LogSource::Message(MessageType::INFO) => "info",
            LogSource::Message(_) => "log",
            LogSource::Flux => "flux",
        }
    }
}
