use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Instant;

use flux_agent::EntryId;
use gpui::{ListOffset, ListState, Pixels};

use crate::model::cards::Decision;
use crate::model::transcript::{FoldKey, Item};
use crate::search::SearchMarks;
use crate::ui::transcript::{
    DecodedThumb, Fold, Glide, MailMeasure, MatchLine, MatchSeek, Parsed, PictureJob, Typing,
};
use flux_base::components as ui;
use flux_base::selection;

/// The transcript's state in its chat: the list, what the user expanded, parsed Markdown.
pub struct TranscriptState {
    pub(in crate::ui::transcript) list: ListState,
    /// The list's items as of the last sync.
    pub(in crate::ui::transcript) items: Vec<Item>,
    /// What each item looked like when it was last measured.
    pub(in crate::ui::transcript) fingerprints: Vec<u64>,
    /// How many entries there were at the last sync: the user's new message brings the view down.
    pub(in crate::ui::transcript) entry_count: usize,
    /// The item that shows each entry; a subagent's entries — by the item of their Agent call.
    pub(in crate::ui::transcript) item_of: HashMap<EntryId, usize>,
    /// Entries whose expansion the user flipped (tool details, thinking, a card's output).
    pub(crate) toggled: HashSet<EntryId>,
    /// Action groups and shared rows opened by a click or a search match.
    pub(in crate::ui::transcript) opened: HashSet<FoldKey>,
    /// How the user let the calls go, by the call's id: a quiet line in the conversation.
    pub(in crate::ui) decisions: HashMap<String, Decision>,
    /// Long outputs and diffs the user asked to see whole.
    pub(in crate::ui::transcript) unclipped: HashSet<EntryId>,
    /// Long inter-agent mailbox messages the user explicitly expanded.
    pub(in crate::ui::transcript) mail_expanded: HashSet<EntryId>,
    /// A mailbox message the user explicitly collapsed even while it holds the current search match.
    pub(crate) mail_search_collapsed: Option<EntryId>,
    /// Measured visual-line fold geometry per mailbox entry and layout width.
    pub(in crate::ui::transcript) mail_measure: Rc<RefCell<HashMap<EntryId, MailMeasure>>>,
    /// Set during `MailBody::prepaint` when a mailbox card's measured fold state changed.
    pub(in crate::ui::transcript) mail_remeasured: Rc<Cell<bool>>,
    /// Claude's texts and thinking, parsed (and highlighted once complete), by entry.
    pub(in crate::ui::transcript) texts: HashMap<EntryId, Parsed>,
    /// The answers being typed out.
    pub(in crate::ui::transcript) typing: Typing,
    /// Decoded BGRA thumbnails for user attachments and tool result images, by entry and index.
    /// Released from gpui's GPU sprite atlas via [`TranscriptState::release_images`].
    pub(in crate::ui::transcript) images: HashMap<(EntryId, usize), DecodedThumb>,
    /// Thumbnails asked for while drawing (missing or let go): decoded at the next sync.
    pub(in crate::ui::transcript) wanted: RefCell<HashMap<(EntryId, usize), PictureJob>>,
    /// The draw (`frame`) each thumbnail was last drawn in: the least recent go first beyond
    /// [`THUMB_BUDGET`](crate::ui::transcript::implementations::transcript_state::THUMB_BUDGET).
    pub(in crate::ui::transcript) thumb_drawn: RefCell<HashMap<(EntryId, usize), u64>>,
    /// When the transcript was last drawn: a chat out of sight for [`THUMB_IDLE`](crate::ui::transcript::implementations::thumbnails::THUMB_IDLE) lets its
    /// thumbnails go.
    pub(in crate::ui::transcript) last_drawn: Cell<Instant>,
    /// The check for that is scheduled.
    pub(in crate::ui::transcript) thumb_sweep: bool,
    /// The check asked the chat to draw (a chat in sight but still isn't drawn again): not
    /// drawn by the next check — out of sight.
    pub(in crate::ui::transcript) thumb_probe: Cell<bool>,
    // Text selection with the mouse (`selection`).
    /// The text selected in one message.
    pub(crate) selection: Option<selection::Selection>,
    /// The messages' texts as last drawn: where the mouse is in them.
    pub(crate) drawn: selection::Drawn,
    /// The transcript's draws, counted: a message's texts are numbered anew in each.
    pub(in crate::ui::transcript) frame: Cell<u64>,
    /// The copy button that shows a check mark, and since when.
    pub(in crate::ui::transcript) copied: Option<(EntryId, ui::Copied)>,
    /// An entry to bring into view at the next sync ([`TranscriptState::reveal`]).
    pub(in crate::ui::transcript) reveal: Option<EntryId>,
    /// The view goes to it at once rather than gliding ([`TranscriptState::reveal_at_once`]).
    pub(in crate::ui::transcript) reveal_at_once: bool,
    /// The session changed since the last sync.
    pub(in crate::ui::transcript) dirty: bool,
    /// What it shows: `None` — the session's conversation; an Agent call — its subagent's (the
    /// subagent's view, part 10.2).
    pub(crate) scope: Option<EntryId>,
    /// The chat's search (⌘F): the matches to mark, the current one opened (part 10.2).
    pub(crate) search: Option<SearchMarks>,
    /// Where the current match was drawn in a step's line, and the way of the view to a match.
    pub(in crate::ui::transcript) match_line: Rc<Cell<Option<MatchLine>>>,
    pub(in crate::ui::transcript) seek: Option<MatchSeek>,

    // What a click on something that runs (a background command, the session's status) brought
    // into sight.
    /// The entry and since when: it shows highlighted for a moment ([`REVEALED_HOLD`](crate::transcript::REVEALED_HOLD)).
    pub(in crate::ui::transcript) revealed: Option<(EntryId, Instant)>,
    /// Entries such a click opened: they stay open until the user closes them.
    pub(in crate::ui::transcript) shown: HashSet<EntryId>,

    // Motion (2026-10-28). The list draws only what is in view and builds each row anew, so what
    // moves is driven by the times kept here, never by element ids: an appearance doesn't replay
    // when its row scrolls back into view or a streamed delta changes it.
    /// The list has been synced once: entries known then were there before the chat looked.
    pub(in crate::ui::transcript) synced: bool,
    /// The newest entry known at the last sync: newer ones arrived since.
    pub(in crate::ui::transcript) newest: Option<EntryId>,
    /// The session's saved conversation was still being read at the last sync: what comes with it
    /// isn't an arrival.
    pub(in crate::ui::transcript) loading: bool,
    /// Entries that arrived while the chat was open, and when: the user's message rises from the
    /// field, Claude's blocks fade in, the "Done" card pops.
    pub(in crate::ui::transcript) arrived: HashMap<EntryId, Instant>,
    /// Bodies unfolding or folding away after a click on a row, a card or a group.
    pub(in crate::ui::transcript) folds: HashMap<FoldKey, Fold>,
    /// The natural height of each folding body as last drawn: its clip glides to it.
    pub(in crate::ui::transcript) fold_heights: Rc<RefCell<HashMap<FoldKey, Pixels>>>,
    /// A redraw at the next animation tick is on its way ([`request_tick`](crate::ui::transcript::request_tick)).
    pub(in crate::ui::transcript) tick_pending: Rc<Cell<bool>>,
    /// A jump gliding to its place ([`Glide`]); the wheel drops it (the list's scroll handler).
    pub(in crate::ui::transcript) glide: Rc<Cell<Option<Glide>>>,
    /// The "↓" button was drawn last frame, and since when it leaves: it fades out, taking no
    /// input, once the view is back at the end.
    pub(in crate::ui::transcript) jump_shown: Cell<bool>,
    pub(in crate::ui::transcript) jump_left: Cell<Option<Instant>>,
    /// Where the view was when the conversation went from memory: it comes back there once the
    /// conversation is read again ([`TranscriptState::return_to`]).
    pub(in crate::ui::transcript) return_to: Option<ListOffset>,
}
