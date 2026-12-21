use std::collections::HashMap;
use std::time::Instant;

use gpui::{Entity, EntityId, FocusHandle, ScrollHandle, Subscription};

use crate::ClaudeStore;
use crate::model::console::{Picks, RowKey, Section};
use crate::status::Tone;
use crate::ui::console::{Menu, Shown, Waiting};
use flux_base::input::TextInput;
use flux_base::motion::{Disclosure, Leaving};

pub struct ClaudeConsole {
    pub(in crate::ui::console) store: Entity<ClaudeStore>,
    pub(in crate::ui::console) focus_handle: FocusHandle,
    /// Filters "All" by title and first prompt.
    pub(in crate::ui::console) filter: Entity<TextInput>,
    pub(in crate::ui::console) selected: Option<RowKey>,
    pub(in crate::ui::console) hovered: Option<RowKey>,
    /// Active agent filter chip (`None` = All, `Some("gemini")` = Gemini only, …).
    pub(in crate::ui::console) agent_filter: Option<String>,
    /// The history's groups that are open: "Recent" and "This Week" by default, not "All" (it can
    /// be long).
    pub(in crate::ui::console) recent_open: bool,
    pub(in crate::ui::console) week_open: bool,
    pub(in crate::ui::console) all_open: bool,
    /// "All" shows the archived sessions too.
    pub(in crate::ui::console) show_archived: bool,
    /// The answers picked so far for a question card, by its request id: several questions go
    /// step by step, several answers toggle.
    pub(in crate::ui::console) picks: HashMap<String, Picks>,
    pub(in crate::ui::console) menu: Option<Menu>,
    pub(in crate::ui::console) scroll: ScrollHandle,
    /// The country check's last answer blocked Claude: while it asks again, the banner says so.
    pub(in crate::ui::console) region_blocked: bool,
    /// The history's groups opening and closing: the chevron of one the user clicked turns, the
    /// rows of one they opened unfold.
    pub(in crate::ui::console) disclosure: Disclosure<Section>,
    /// The rows of the last frame, to tell the ones that have just come; `None` before the first.
    pub(in crate::ui::console) shown: Option<Shown>,
    /// The rows that came after the first frame, and when: they drop into place.
    pub(in crate::ui::console) arrivals: HashMap<RowKey, Instant>,
    /// Each live session's phrase tone, and when it last changed: the phrase fades in in its new
    /// tone (Working → Done → Asks).
    pub(in crate::ui::console) tones: HashMap<EntityId, (Tone, Option<Instant>)>,
    /// What each live session shows open under it — a question card as last drawn, a plan's
    /// approval — by its request.
    pub(in crate::ui::console) waiting: HashMap<EntityId, (String, Waiting)>,
    /// The cards just answered (here or in the chat): drawn on, taking no input, as they collapse.
    pub(in crate::ui::console) answered: HashMap<EntityId, Leaving<Waiting>>,
    pub(in crate::ui::console) _subscriptions: Vec<Subscription>,
}
