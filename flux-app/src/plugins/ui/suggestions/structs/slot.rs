use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui::{EntityId, WeakEntity};

use crate::base::motion;
use crate::plugins::ui::suggestions::Content;
use crate::workspace::Workspace;

/// The banner of a window's editor area as it comes and goes (`crate::base::motion`): it slides down
/// from under the tabs when it comes to the editor in sight (the catalog read meanwhile, the
/// plugin removed), as the find bar does; dismissed — Ignore, the plugin installed — it fades out
/// taking no input while the room it took closes. Another editor in sight (a tab switch, a file
/// opened) shows its banner at once, as the editor itself shows. The suggestion is gone by the
/// time the banner leaves, so its state lives here, one per window (its workspace).
pub(in crate::plugins::ui::suggestions) struct Slot {
    pub(in crate::plugins::ui::suggestions) workspace: WeakEntity<Workspace>,
    /// The editor whose banner the slot shows.
    pub(in crate::plugins::ui::suggestions) editor: Option<EntityId>,
    /// What the banner shows; `None` once it has gone.
    pub(in crate::plugins::ui::suggestions) content: Option<Content>,
    /// The banner that went, fading out.
    pub(in crate::plugins::ui::suggestions) leaving: Option<motion::Leaving<Content>>,
    /// How much of the banner's room shows, from and to, since when ([`motion::SMOOTH`]).
    pub(in crate::plugins::ui::suggestions) reveal: (f32, f32, Instant),
    /// The banner's height as last laid out, the gap above it included: how far it slides (the
    /// first slide starts from the frame that measured it).
    pub(in crate::plugins::ui::suggestions) height: Rc<Cell<f32>>,
}
