use std::time::Duration;

use crate::base::ui::motion::Curve;

// --- Appearing ---

/// An element coming into view, once — the first frame its id is drawn (an id drawn again after a
/// frame without it starts over: key it by the thing shown, e.g. the popover's entity). It fades
/// in, grows from a scale around its origin and slides from an offset, on a curve, after a delay.
/// Off: it simply appears.
///
/// Inside a list that recycles its rows (`uniform_list`, `list`), a row scrolled back into view
/// would appear again — drive those from the model's timestamps instead ([`progress`](crate::base::ui::motion::implementations::timing::progress)).
#[derive(Clone, Copy, Debug)]
pub struct Appear {
    pub(in crate::base::ui::motion) curve: Curve,
    pub(in crate::base::ui::motion) delay: Duration,
    pub(in crate::base::ui::motion) scale: f32,
    pub(in crate::base::ui::motion) origin: (f32, f32),
    pub(in crate::base::ui::motion) offset: (f32, f32),
    /// The share of the curve the fade takes: it ends before the movement does.
    pub(in crate::base::ui::motion) fade: f32,
}
