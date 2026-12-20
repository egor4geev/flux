use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use flux_plugin::api::ui::{PanelContent, PanelTab};
use gpui::{Bounds, Entity, ListState, Pixels, Subscription, Task};

use crate::base::components as ui;
use crate::base::input::TextInput;
use crate::plugins::emoji::{Emoji, Tone};
use crate::plugins::model::conversation::panel::{EmojiSection, Row};

/// The panel's state: open or not, the tab, the plugin's content by tab, the rows of the tab shown.
pub(in crate::plugins::ui::conversation) struct Panel {
    pub(in crate::plugins::ui::conversation::panel) open: bool,
    /// Openings so far: the panel appears anew each time (its motion's id).
    pub(in crate::plugins::ui::conversation::panel) opened: u64,
    pub(in crate::plugins::ui::conversation::panel) tab: PanelTab,
    /// The plugin's content of the stickers' and the GIFs' tabs; none — not come yet.
    pub(in crate::plugins::ui::conversation::panel) stickers: Option<PanelContent>,
    pub(in crate::plugins::ui::conversation::panel) gifs: Option<PanelContent>,
    /// The search field (made when the panel first opens) and each tab's search.
    pub(in crate::plugins::ui::conversation::panel) search: Option<Entity<TextInput>>,
    pub(in crate::plugins::ui::conversation::panel) queries: [String; 3],
    /// The emoji tab's sections, and what they are made of: the recent ones as the panel
    /// opened, the tone.
    pub(in crate::plugins::ui::conversation::panel) emoji: Vec<EmojiSection>,
    pub(in crate::plugins::ui::conversation::panel) recent: Vec<&'static Emoji>,
    pub(in crate::plugins::ui::conversation::panel) tone: Tone,
    pub(in crate::plugins::ui::conversation::panel) rows: Vec<Row>,
    pub(in crate::plugins::ui::conversation::panel) list: ListState,
    /// The section in sight: the strip marks it.
    pub(in crate::plugins::ui::conversation::panel) current: usize,
    pub(in crate::plugins::ui::conversation::panel) search_timer: Option<Task<()>>,
    /// The last `panel-visible` sent, when, and the timer of the one waiting for its turn.
    pub(in crate::plugins::ui::conversation::panel) visible_sent: Option<(String, String)>,
    pub(in crate::plugins::ui::conversation::panel) visible_at: Option<Instant>,
    pub(in crate::plugins::ui::conversation::panel) visible_timer: Option<Task<()>>,
    /// `panel-load-more` went out in this state of the tab's content (by tab).
    pub(in crate::plugins::ui::conversation::panel) asked_more: [bool; 3],
    /// Where the ☺ button was drawn: a press on it isn't one outside the panel.
    pub(in crate::plugins::ui::conversation::panel) button: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// The tabs' gliding pill.
    pub(in crate::plugins::ui::conversation::panel) segments: Rc<ui::Segments>,
    pub(in crate::plugins::ui::conversation::panel) _search_events: Option<Subscription>,
}
