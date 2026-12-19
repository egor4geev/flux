/// An ephemeral RAM-only image attachment carried on a [`TriggerEvent`] (plugin API 0.10, e.g.
/// a Telegram photo or video-note storyboard collage). Never persisted to `flow-state.bin` or
/// `flow-runs.jsonl`.
///
/// [`TriggerEvent`]: crate::TriggerEvent
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaAttachment {
    /// MIME type: `"image/jpeg"`, `"image/png"`, `"image/webp"`, or `"image/gif"`.
    pub media_type: String,
    pub data: Vec<u8>,
    /// Optional short non-sensitive description (e.g. `"Video note storyboard (9 frames, 0:24)"`).
    pub caption: Option<String>,
}
