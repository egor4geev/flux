use std::time::Instant;

use crate::agents::ui::transcript::GlideTo;

/// A jump of the conversation gliding to its place ([`motion::SCROLL`](crate::base::motion::SCROLL)): "Jump to Latest", the
/// user's message sent while scrolled up, an entry revealed, the search's next match. The list
/// knows the heights of its items only once it has measured them, so the glide keeps no pixel
/// positions: each frame it puts the list at the target and back by what is left of the way —
/// it lands exactly on the target however the heights on the way turn out, and a glide to the
/// end goes along with content growing there. A way longer than the view starts a view short of
/// the target: the list jumps most of a long way and glides the last screen. Scrolling by hand
/// takes over (the list's scroll handler drops the glide).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::agents::ui::transcript) struct Glide {
    pub(in crate::agents::ui::transcript) to: GlideTo,
    /// How far short of the target the glide starts, in pixels: above it when positive.
    pub(in crate::agents::ui::transcript) short: f32,
    pub(in crate::agents::ui::transcript) since: Instant,
}
