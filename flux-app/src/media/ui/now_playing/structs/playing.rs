use gpui::WeakEntity;

use crate::plugins::conversation::Conversation;

#[derive(Default)]
pub(in crate::media::ui::now_playing) struct Playing {
    /// The conversation whose voice message plays (or is paused).
    pub(in crate::media::ui::now_playing) conversation: Option<WeakEntity<Conversation>>,
    /// The voice and round messages' speed (1×, 1.5×, 2×); 0 — not chosen yet (1×).
    pub(in crate::media::ui::now_playing) speed: f32,
    /// Their volume, the slider's place 0.0–1.0; none — not moved yet (1.0).
    pub(in crate::media::ui::now_playing) volume: Option<f32>,
}
