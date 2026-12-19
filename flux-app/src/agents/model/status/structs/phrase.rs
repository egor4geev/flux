use crate::agents::model::status::Tone;

/// One phrase of what a session does now, for the console's row (part «Пульт Claude»): "Running
/// tests · 12 s", "Reading config.rs", "Asks: which schema?", "Done · 7 files".
#[derive(Debug, Clone, PartialEq)]
pub struct Phrase {
    pub text: String,
    pub tone: Tone,
}
