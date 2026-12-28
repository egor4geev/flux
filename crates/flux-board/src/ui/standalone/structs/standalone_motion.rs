use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui::{Bounds, Pixels};

use crate::ui::standalone::enums::standalone_motion_phase::StandaloneMotionPhase;

/// Last painted flying card geometry so an interrupted open reverses smoothly from that frame.
pub(in crate::ui::standalone) type PaintedCardCell = Rc<Cell<Option<(Bounds<Pixels>, f32)>>>;

/// Drives smooth opening/closing geometry and snapshot-to-live-page crossfade for
/// [`StandaloneBoard`](crate::ui::standalone::StandaloneBoard), honoring Reduce Motion.
#[derive(Default)]
pub(in crate::ui::standalone) struct StandaloneMotion {
    pub(in crate::ui::standalone) phase: StandaloneMotionPhase,
    pub(in crate::ui::standalone) progress: f32,
    /// Timestamp when the native page first became ready for the active board (`FADE` out).
    pub(in crate::ui::standalone) reveal_since: Option<Instant>,
    /// Current opacity of the snapshot cover painted above the ready native surface (`1.0 -> 0.0`).
    pub(in crate::ui::standalone) reveal_opacity: f32,
    /// True once the live page has been revealed for the active board (avoids re-fading after
    /// temporary workspace overlays such as Quick Switcher).
    pub(in crate::ui::standalone) revealed_once: bool,
    /// Last painted flying card geometry so an interrupted open reverses smoothly from that frame.
    pub(in crate::ui::standalone) last_card: PaintedCardCell,
    pub(in crate::ui::standalone) last_chrome: Cell<f32>,
}
