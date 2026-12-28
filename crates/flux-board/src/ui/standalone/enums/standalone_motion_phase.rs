use std::rc::Rc;
use std::time::Instant;

use gpui::{Bounds, Pixels};

/// Live lookup returning the destination gallery card's `(bounds, corner_radius)` during return.
pub type TargetRectLookup = Rc<dyn Fn() -> Option<(Bounds<Pixels>, f32)>>;

/// Active full-screen transition phase of [`StandaloneBoard`](crate::ui::standalone::StandaloneBoard).
#[derive(Default)]
pub(in crate::ui::standalone) enum StandaloneMotionPhase {
    #[default]
    Still,
    Opening {
        from: Option<(Bounds<Pixels>, f32)>,
        since: Instant,
    },
    Closing {
        from: Option<(Bounds<Pixels>, f32)>,
        from_chrome: f32,
        target: Option<TargetRectLookup>,
        since: Instant,
    },
}
