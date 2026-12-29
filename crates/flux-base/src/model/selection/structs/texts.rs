use gpui::Pixels;

use crate::model::selection::Text;

/// The texts of a message as drawn last, by the frame (the transcript's draw count) they were
/// drawn in: a new frame starts the list over.
#[derive(Default)]
pub struct Texts {
    pub(crate) frame: u64,
    pub(crate) texts: Vec<Text>,
    /// Optional vertical bottom clip in window coordinates when a message body is collapsed.
    pub(crate) clip_bottom: Option<Pixels>,
}
