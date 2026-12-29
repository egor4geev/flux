use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use flux_agent::EntryId;
use gpui::{App, ListAlignment, ListOffset, ListState, WeakEntity, px};

use crate::chat::AgentChat;
use crate::model::transcript::FoldKey;
use crate::services::transcript::expand_all;
use crate::ui::transcript::{DecodedThumb, Fold, Glide, GlideTo, Redraw, TranscriptState};
use flux_base::motion::{self, Curve};

/// How long an entry a click brought into sight stays highlighted, then how long the highlight
/// takes to fade.
pub(crate) const REVEALED_HOLD: Duration = Duration::from_millis(1600);

pub(crate) const REVEALED_FADE: Duration = Duration::from_millis(500);

/// What one transcript's decoded thumbnails may take beyond those drawn now.
pub(in crate::ui::transcript) const THUMB_BUDGET: u64 = 16 * 1024 * 1024;

impl TranscriptState {
    pub fn new(chat: WeakEntity<AgentChat>) -> Self {
        let list = ListState::new(0, ListAlignment::Bottom, px(600.));
        let glide: Rc<Cell<Option<Glide>>> = Rc::default();
        // The "↓" button follows the scroll position; scrolling by hand stops a glide.
        list.set_scroll_handler({
            let glide = glide.clone();
            move |_, _, cx| {
                glide.set(None);
                chat.update(cx, |_, cx| cx.notify()).ok();
            }
        });
        Self {
            list,
            items: Vec::new(),
            fingerprints: Vec::new(),
            entry_count: 0,
            item_of: HashMap::new(),
            toggled: HashSet::new(),
            opened: HashSet::new(),
            decisions: HashMap::new(),
            unclipped: HashSet::new(),
            mail_expanded: HashSet::new(),
            mail_search_collapsed: None,
            mail_measure: Rc::default(),
            mail_remeasured: Rc::default(),
            texts: HashMap::new(),
            typing: Default::default(),
            images: HashMap::new(),
            wanted: RefCell::default(),
            thumb_drawn: RefCell::default(),
            last_drawn: Cell::new(Instant::now()),
            thumb_sweep: false,
            thumb_probe: Cell::new(false),
            selection: None,
            drawn: Default::default(),
            frame: Cell::new(0),
            copied: None,
            reveal: None,
            reveal_at_once: false,
            dirty: true,
            scope: None,
            search: None,
            match_line: Rc::default(),
            seek: None,
            revealed: None,
            shown: HashSet::new(),
            synced: false,
            newest: None,
            loading: false,
            arrived: HashMap::new(),
            folds: HashMap::new(),
            fold_heights: Rc::default(),
            tick_pending: Rc::default(),
            glide,
            jump_shown: Cell::new(false),
            jump_left: Cell::new(None),
            return_to: None,
        }
    }

    /// The conversation of the subagent of the Agent call `tool` (part 10.2).
    pub fn scoped(chat: WeakEntity<AgentChat>, tool: EntryId) -> Self {
        Self {
            scope: Some(tool),
            ..Self::new(chat)
        }
    }

    /// The entry of the search's current match: it shows opened and whole.
    pub(in crate::ui::transcript) fn search_current(&self) -> Option<EntryId> {
        self.search.as_ref()?.current.map(|(entry, _)| entry)
    }

    /// The session changed: the next frame compares the entries again.
    pub fn invalidate(&mut self) {
        self.typing.changed.get_or_insert_with(Instant::now);
        self.dirty = true;
    }

    /// Drops every decoded thumbnail from gpui's GPU sprite atlas so closed chats free VRAM.
    pub(crate) fn release_images(&mut self, cx: &mut App) {
        for (_, thumb) in self.images.drain() {
            if let DecodedThumb::Ready { image, .. } = thumb {
                cx.drop_image(image, None);
            }
        }
        self.wanted.borrow_mut().clear();
    }

    /// Lets decoded thumbnails go, keeping their sizes: those not drawn in the last two draws
    /// beyond [`THUMB_BUDGET`] (least recently drawn first), or all of them (`all`: the chat is
    /// out of sight).
    pub(in crate::ui::transcript) fn trim_thumbnails(&mut self, all: bool, cx: &mut App) {
        let drawn = self.thumb_drawn.borrow();
        let mut ready: Vec<(u64, (EntryId, usize), u64)> = self
            .images
            .iter()
            .filter_map(|(key, thumb)| match thumb {
                DecodedThumb::Ready { image, .. } => Some((
                    drawn.get(key).copied().unwrap_or(0),
                    *key,
                    flux_media_ui::image_memory::render_image_bytes(image),
                )),
                _ => None,
            })
            .collect();
        drop(drawn);
        let mut total: u64 = ready.iter().map(|(_, _, bytes)| bytes).sum();
        if !all && total <= THUMB_BUDGET {
            return;
        }
        ready.sort();
        let now = self.frame.get();
        for (frame, key, bytes) in ready {
            if !all && (total <= THUMB_BUDGET || frame + 2 > now) {
                break;
            }
            if let Some(DecodedThumb::Ready {
                image,
                width,
                height,
            }) = self.images.remove(&key)
            {
                cx.drop_image(image, None);
                self.images
                    .insert(key, DecodedThumb::Released { width, height });
                total -= bytes;
            }
        }
    }

    /// Its decoded thumbnails (the memory report).
    pub fn count_images(&self, tally: &mut flux_media_ui::image_memory::Tally) {
        for thumb in self.images.values() {
            if let DecodedThumb::Ready { image, .. } = thumb {
                tally.image(image);
            }
        }
    }

    /// Where the view is, to come back to once the conversation is read again (release 0.9.0,
    /// «lazy chats»): `None` at the end, where a fresh list starts anyway.
    pub(crate) fn kept_place(&self) -> Option<ListOffset> {
        (!self.at_bottom() && !self.items.is_empty()).then(|| self.list.logical_scroll_top())
    }

    /// The view goes to `place` ([`Self::kept_place`]) when the conversation is next synced in full.
    pub(crate) fn return_to(&mut self, place: Option<ListOffset>) {
        self.return_to = place;
    }

    /// The end of the conversation is in view: new content scrolls in.
    pub fn at_bottom(&self) -> bool {
        self.list.logical_scroll_top().item_ix >= self.list.item_count()
    }

    /// Scrolls the conversation so the entry `id` is in sight — a subagent's entry by its Agent
    /// call, a step by its group (opened) — when the chat is drawn next: the caller redraws it
    /// (`cx.notify()` on the chat). A click on a session tab's status, a match of the search
    /// (part 10.2).
    /// The view glides there ([`motion::SCROLL`]).
    pub fn reveal(&mut self, id: EntryId) {
        self.reveal = Some(id);
        self.reveal_at_once = false;
        self.dirty = true;
    }

    /// [`TranscriptState::reveal`] at once: the first match of a query being typed follows the
    /// keys.
    pub fn reveal_at_once(&mut self, id: EntryId) {
        self.reveal(id);
        self.reveal_at_once = true;
    }

    /// Like [`TranscriptState::reveal`], and the entry opens and shows highlighted for a moment:
    /// what a click on a background command or the session's status asked to see. The caller
    /// redraws the chat when the highlight should fade and end (`REVEALED_HOLD`).
    pub fn reveal_highlighted(&mut self, id: EntryId) -> Instant {
        let at = Instant::now();
        self.reveal(id);
        self.shown.insert(id);
        self.revealed = Some((id, at));
        at
    }

    /// The highlight of [`TranscriptState::reveal_highlighted`] at `at` is over.
    pub fn end_highlight(&mut self, at: Instant) {
        if self.revealed.is_some_and(|(_, since)| since == at) {
            self.revealed = None;
        }
    }

    /// How long the entry `id` has been highlighted, while it is.
    pub(in crate::ui::transcript) fn highlighted(&self, id: EntryId) -> Option<Duration> {
        self.revealed
            .filter(|(revealed, _)| *revealed == id)
            .map(|(_, at)| at.elapsed())
            .filter(|elapsed| *elapsed < REVEALED_HOLD + REVEALED_FADE)
    }

    /// Takes the view to the end ("Jump to Latest", the user's message sent while scrolled up),
    /// gliding there.
    pub fn scroll_to_bottom(&self) {
        if self.at_bottom() {
            self.glide.set(None);
            self.place(GlideTo::End, 0.);
            return;
        }
        let from = self.view_top();
        self.place(GlideTo::End, 0.);
        let target = self.view_top();
        self.glide_from(GlideTo::End, from, target);
    }

    /// The view's top, in pixels down the list as far as its items are measured.
    pub(in crate::ui::transcript) fn view_top(&self) -> f32 {
        // At the end the list keeps no position of its own: its top is a view above the end.
        let end = f32::from(self.list.max_offset_for_scrollbar().height);
        self.list_top().min(end).max(0.)
    }

    /// The list's scroll position in pixels down the list, as it was set: past the end when it
    /// was set there (the list draws it at the end).
    pub(in crate::ui::transcript) fn list_top(&self) -> f32 {
        -f32::from(self.list.scroll_px_offset_for_scrollbar().y)
    }

    /// Puts the list `short` pixels short of `to` (above it when positive).
    pub(in crate::ui::transcript) fn place(&self, to: GlideTo, short: f32) {
        match to {
            GlideTo::End => {
                self.list.scroll_to(ListOffset {
                    item_ix: self.list.item_count(),
                    offset_in_item: px(0.),
                });
                if short > 0. {
                    let view = f32::from(self.list.viewport_bounds().size.height);
                    self.list.scroll_by(px(-(view + short)));
                }
            }
            GlideTo::Place(item_ix, offset_in_item) => {
                self.list.scroll_to(ListOffset {
                    item_ix,
                    offset_in_item,
                });
                self.list.scroll_by(px(-short));
            }
        }
    }

    /// The list is at `to` (whose top is at `target`): it glides there from the view's top at
    /// `from` when animations are on.
    pub(in crate::ui::transcript) fn glide_from(&self, to: GlideTo, from: f32, target: f32) {
        let limit = f32::from(self.list.viewport_bounds().size.height);
        let glide = (motion::enabled() && limit > 0.)
            .then(|| Glide::new(to, from, target, limit, Instant::now()))
            .flatten();
        if let Some(glide) = glide {
            self.place(to, glide.short);
        }
        self.glide.set(glide);
    }

    /// This frame's step of a glide: the list goes where the glide has it now. Taken before the
    /// list learns what changed, while the heights it knows are those it has just drawn.
    pub(in crate::ui::transcript) fn step_glide(&self) {
        let Some(glide) = self.glide.get() else {
            return;
        };
        let (short, done) = glide.left(Instant::now());
        self.place(glide.to, short);
        if done {
            self.glide.set(None);
        }
    }

    /// The view glides to the end: the "↓" button has done its job.
    pub(in crate::ui::transcript) fn gliding_to_end(&self) -> bool {
        self.glide
            .get()
            .is_some_and(|glide| glide.to == GlideTo::End)
    }

    pub(in crate::ui::transcript) fn expanded(&self, id: EntryId, default: bool) -> bool {
        if self.search_current() == Some(id) {
            return true;
        }
        let default = default || self.shown.contains(&id);
        (default || expand_all()) != self.toggled.contains(&id)
    }

    /// Whether a long inter-agent mailbox message is currently expanded (by user click or active
    /// search match).
    pub(in crate::ui::transcript) fn mail_is_expanded(&self, id: EntryId) -> bool {
        self.mail_expanded.contains(&id)
            || (self.search_current() == Some(id) && self.mail_search_collapsed != Some(id))
    }

    /// Flips a mailbox message between collapsed (10-line preview) and expanded (full body).
    pub(in crate::ui::transcript) fn toggle_mail_expanded(&mut self, id: EntryId) {
        if self.mail_is_expanded(id) {
            self.mail_expanded.remove(&id);
            if self.search_current() == Some(id) {
                self.mail_search_collapsed = Some(id);
            }
            if self
                .selection
                .as_ref()
                .is_some_and(|selection| selection.entry == id)
            {
                self.selection = None;
            }
        } else {
            self.mail_expanded.insert(id);
            if self.mail_search_collapsed == Some(id) {
                self.mail_search_collapsed = None;
            }
        }
        self.invalidate();
    }

    /// Flips the expansion of `id`, which was `expanded`: its body unfolds or folds away.
    pub(in crate::ui::transcript) fn toggle(&mut self, id: EntryId, expanded: bool) {
        if !self.toggled.remove(&id) {
            self.toggled.insert(id);
        }
        self.fold(FoldKey::Entry(id), !expanded, Redraw::Frame);
        self.dirty = true;
    }

    /// The body of `id` starts to unfold (`open`) or fold away — from where a fold still running
    /// has it.
    pub(in crate::ui::transcript) fn fold(&mut self, id: FoldKey, open: bool, redraw: Redraw) {
        self.folds.retain(|_, fold| fold.running());
        if !motion::enabled() {
            return;
        }
        let from = match self.folds.get(&id) {
            Some(fold) => fold.shown(),
            None => {
                // Measured anew: the body may have grown since it was last folded.
                self.fold_heights.borrow_mut().remove(&id);
                if open { 0. } else { 1. }
            }
        };
        self.folds.insert(
            id,
            Fold {
                since: Instant::now(),
                open,
                from,
                redraw,
            },
        );
    }

    /// The fold of the body of `id`, while it runs toward `open`.
    pub(in crate::ui::transcript) fn folding(&self, id: FoldKey, open: bool) -> Option<Fold> {
        self.folds
            .get(&id)
            .copied()
            .filter(|fold| fold.open == open && fold.running())
    }

    /// Since when the entry `id` appears, while it does.
    pub(in crate::ui::transcript) fn arriving(&self, id: EntryId, curve: Curve) -> Option<Instant> {
        self.arrived
            .get(&id)
            .copied()
            .filter(|since| motion::running(*since, curve))
    }

    /// Action groups and their shared rows start closed, including while streaming.
    pub(in crate::ui::transcript) fn group_open(&self, id: FoldKey) -> bool {
        expand_all() || self.opened.contains(&id)
    }

    pub(in crate::ui::transcript) fn just_copied(&self, id: EntryId) -> bool {
        self.copied
            .is_some_and(|(copied, at)| copied == id && at.showing())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::SearchMarks;
    use flux_base::markdown::Needle;
    use flux_base::selection::{Point, Selection};

    #[test]
    fn mail_fold_state_is_independent_and_respects_search_and_selection() {
        let mut state = TranscriptState::new(WeakEntity::new_invalid());
        assert!(!state.mail_is_expanded(1));
        assert!(!state.mail_is_expanded(2));

        // Expanding entry 1 leaves entry 2 collapsed.
        state.toggle_mail_expanded(1);
        assert!(state.mail_is_expanded(1));
        assert!(!state.mail_is_expanded(2));

        // Collapsing clears any active selection on that entry without touching others.
        state.selection = Some(Selection {
            entry: 1,
            anchor: Point { text: 0, byte: 0 },
            head: Point { text: 0, byte: 5 },
            dragging: false,
        });
        state.toggle_mail_expanded(1);
        assert!(!state.mail_is_expanded(1));
        assert!(state.selection.is_none());

        // Active search match auto-expands entry 2 temporarily.
        state.search = Some(SearchMarks {
            needle: Needle::new("hidden", false),
            current: Some((2, 0)),
        });
        assert!(state.mail_is_expanded(2));
        assert!(!state.mail_is_expanded(1));

        // Explicit collapse while search is active still collapses entry 2.
        state.toggle_mail_expanded(2);
        assert!(!state.mail_is_expanded(2));

        // Clearing search returns to default collapsed state.
        state.search = None;
        state.mail_search_collapsed = None;
        assert!(!state.mail_is_expanded(2));
    }
}
