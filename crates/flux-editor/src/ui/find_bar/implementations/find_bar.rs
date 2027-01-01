use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use flux_search::{BufferMatches, QueryError, SearchQuery, find_all, replacement_for};
use gpui::{App, AppContext, Context, Entity, Focusable, Window};

use crate::ui::find_bar::{
    Counter, FindBar, SearchMode, Status, counter_label, escape_regex, exact_match, find_field,
    match_around, next_match, replaced_label, step_index,
};
use crate::{Editor, EditorEvent};
use flux_base::i18n::tr;
use flux_base::icons::IconName;
use flux_base::input::InputEvent;
use flux_base::motion;

impl FindBar {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = cx.new(|cx| find_field(tr("Find"), IconName::Search, cx));
        let replacement = cx.new(|cx| find_field(tr("Replace"), IconName::Replace, cx));
        let subscriptions = vec![cx.subscribe_in(
            &query,
            window,
            |this, _, event: &InputEvent, _, cx| match event {
                InputEvent::Changed => {
                    if this.searched.as_ref() != Some(&this.search_query(cx)) {
                        this.search(SearchMode::Incremental, cx);
                    }
                }
            },
        )];
        Self {
            open: false,
            reveal: (0., 0., Instant::now()),
            height: Rc::new(Cell::new(0.)),
            replace_open: false,
            replace_reveal: (0., 0., Instant::now()),
            replace_height: Rc::new(Cell::new(0.)),
            query,
            replacement,
            case_sensitive: false,
            whole_word: false,
            regex: false,
            editor: None,
            editor_subscription: None,
            status: Status::Idle,
            searched: None,
            generation: 0,
            cancel: Arc::new(AtomicBool::new(false)),
            search_task: None,
            replace_task: None,
            edits: 0,
            select_from: None,
            _subscriptions: subscriptions,
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The bar is in sight: open, or sliding away after it closed.
    pub fn is_shown(&self) -> bool {
        self.open || self.revealed().1 > 0.
    }

    /// How far the slide has come (0 → 1) and how much of the bar shows.
    pub(in crate::ui::find_bar) fn revealed(&self) -> (f32, f32) {
        let (from, to, since) = self.reveal;
        let (t, _) = motion::SMOOTH.at(since.elapsed());
        (t, motion::lerp(from, to, t))
    }

    /// How far the Replace row's unfolding has come (0 → 1) and how much of it shows.
    pub(in crate::ui::find_bar) fn replace_revealed(&self) -> (f32, f32) {
        let (from, to, since) = self.replace_reveal;
        let (t, _) = motion::SMOOTH.at(since.elapsed());
        (t, motion::lerp(from, to, t))
    }

    /// Opens or closes the Replace row: it unfolds or folds from where it is — at once while the
    /// bar itself is sliding in (`animate` false).
    fn set_replace_open(&mut self, open: bool, animate: bool) {
        if self.replace_open == open && animate {
            return;
        }
        self.replace_open = open;
        let to = if open { 1. } else { 0. };
        let from = if animate {
            self.replace_revealed().1
        } else {
            to
        };
        self.replace_reveal = (from, to, Instant::now());
    }

    /// Opens or closes the bar: it slides from where it is.
    fn set_open(&mut self, open: bool) {
        if self.open == open {
            return;
        }
        self.open = open;
        let (_, shown) = self.revealed();
        self.reveal = (shown, if open { 1. } else { 0. }, Instant::now());
    }

    /// Opens the find bar (with replacement when `replace`) for `editor` and moves focus into it.
    /// The query is taken from the selection or the word under the cursor; if focus is already in
    /// the bar, only the field text is selected.
    pub fn deploy(
        &mut self,
        replace: bool,
        editor: Option<Entity<Editor>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = editor else {
            return;
        };
        self.set_active_editor(Some(editor.clone()), window, cx);
        let was_open = self.open;
        let focused_here = was_open && self.contains_focus(window, cx);
        self.set_open(true);
        if replace {
            self.set_replace_open(true, was_open);
        } else if !was_open {
            self.set_replace_open(false, false);
        }

        let seed = (!focused_here).then(|| self.seed(&editor, cx)).flatten();
        let current = self.query.read(cx).text();
        match seed {
            // Changed will start the as-you-type search.
            Some(seed) if seed != current => {
                self.query.update(cx, |query, cx| query.set_text(&seed, cx));
            }
            _ if !was_open => self.search(SearchMode::KeepSelection, cx),
            _ => {}
        }

        let target = if replace && !self.query.read(cx).is_empty() {
            self.replacement.clone()
        } else {
            self.query.clone()
        };
        target.update(cx, |input, cx| input.select_all(cx));
        window.focus(&target.focus_handle(cx));
        cx.notify();
    }

    /// The next (`backward`: previous) match in the active document, cmd-g. With the bar closed,
    /// opens it without touching focus; an empty query is taken from the selection.
    pub fn select_next(&mut self, backward: bool, _: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else {
            return;
        };
        if self.open {
            return self.step(backward, cx);
        }
        if self.query.read(cx).is_empty() {
            let Some(seed) = self.seed(&editor, cx) else {
                return;
            };
            // Changed with this text won't repeat the search: `searched` will already be it.
            self.query.update(cx, |query, cx| query.set_text(&seed, cx));
        }
        self.set_open(true);
        self.search(SearchMode::Step { backward }, cx);
        cx.notify();
    }

    /// The active tab changed, or no tabs are left.
    pub fn set_active_editor(
        &mut self,
        editor: Option<Entity<Editor>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current = self.editor.as_ref().map(|editor| editor.entity_id());
        if current == editor.as_ref().map(Entity::entity_id) {
            return;
        }
        if let Some(old) = self.editor() {
            old.update(cx, |old, cx| old.clear_search_highlights(cx));
        }
        self.cancel_search();
        self.editor = editor.as_ref().map(Entity::downgrade);
        self.editor_subscription = editor
            .as_ref()
            .map(|editor| cx.subscribe_in(editor, window, Self::on_editor_event));
        self.edits = 0;
        self.status = Status::Idle;
        if self.open && !self.query.read(cx).is_empty() {
            self.search(SearchMode::KeepSelection, cx);
        }
        cx.notify();
    }

    fn editor(&self) -> Option<Entity<Editor>> {
        self.editor.as_ref()?.upgrade()
    }

    /// The query from the selection or the word under the cursor; in regex mode it is escaped so
    /// that it is searched literally.
    fn seed(&self, editor: &Entity<Editor>, cx: &App) -> Option<String> {
        let seed = editor.read(cx).search_seed()?;
        Some(if self.regex {
            escape_regex(&seed)
        } else {
            seed
        })
    }

    fn search_query(&self, cx: &App) -> SearchQuery {
        SearchQuery {
            text: self.query.read(cx).text(),
            case_sensitive: self.case_sensitive,
            whole_word: self.whole_word,
            regex: self.regex,
        }
    }

    /// Focus is in one of the bar's fields.
    fn contains_focus(&self, window: &Window, cx: &App) -> bool {
        self.query.focus_handle(cx).is_focused(window)
            || self.replacement.focus_handle(cx).is_focused(window)
    }

    fn on_editor_event(
        &mut self,
        _: &Entity<Editor>,
        event: &EditorEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            EditorEvent::Edited => {
                self.edits += 1;
                if self.open {
                    let mode = self
                        .select_from
                        .take()
                        .map_or(SearchMode::KeepSelection, SearchMode::SelectFrom);
                    self.search(mode, cx);
                }
            }
            EditorEvent::SelectionsChanged
            | EditorEvent::Saved
            | EditorEvent::SaveFailed(_)
            | EditorEvent::GutterMarkClicked { .. } => {}
        }
    }

    // --- Search ---

    /// Searches for the query in the active document in the background; the previous search is
    /// canceled.
    fn search(&mut self, mode: SearchMode, cx: &mut Context<Self>) {
        self.cancel.store(true, Ordering::Relaxed);
        self.search_task = None;
        self.generation += 1;
        let Some(editor) = self.editor() else {
            return;
        };
        let query = self.search_query(cx);
        self.searched = Some(query.clone());
        if query.is_empty() {
            self.status = Status::Idle;
            editor.update(cx, |editor, cx| editor.clear_search_highlights(cx));
            return cx.notify();
        }
        let text = editor.read(cx).document.text().clone();
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel = cancel.clone();
        let generation = self.generation;
        let found = cx.background_spawn(async move { find_all(&text, &query, &cancel) });
        self.search_task = Some(cx.spawn(async move |this, cx| {
            let found = found.await;
            this.update(cx, |this, cx| {
                if this.generation == generation {
                    this.show_results(found, mode, cx);
                }
            })
            .ok();
        }));
    }

    fn show_results(
        &mut self,
        found: Result<BufferMatches, QueryError>,
        mode: SearchMode,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.editor() else {
            return;
        };
        let found = match found {
            Ok(found) => found,
            Err(error) => {
                self.status = Status::Error(error.message.into());
                editor.update(cx, |editor, cx| editor.clear_search_highlights(cx));
                return cx.notify();
            }
        };
        self.status = Status::Found {
            truncated: found.truncated,
        };
        let matches = found.ranges;
        editor.update(cx, |editor, cx| {
            let selection = editor.document.selection().primary();
            let (from, to) = (selection.from(), selection.to());
            let target = match mode {
                SearchMode::Incremental => match_around(&matches, from),
                SearchMode::KeepSelection => None,
                SearchMode::Step { backward } => step_index(&matches, from, to, backward),
                SearchMode::SelectFrom(pos) => next_match(&matches, pos),
            };
            let active = target.or_else(|| exact_match(&matches, from, to));
            let range = target.map(|i| matches[i].clone());
            editor.set_search_highlights(matches, active, cx);
            if let Some(range) = range {
                editor.select_range(range, cx);
                // The first match while typing follows the keys: the view goes there at once
                // (Enter / ⌘G and the match after a replace glide, `flux_base::motion`).
                if matches!(mode, SearchMode::Incremental) {
                    editor.scroll_instantly();
                }
            }
        });
        cx.notify();
    }

    fn cancel_search(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.generation += 1;
        self.search_task = None;
        self.replace_task = None;
        self.select_from = None;
    }

    /// The next or previous match from the selection (based on the matches already found).
    pub(in crate::ui::find_bar) fn step(&mut self, backward: bool, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else {
            return;
        };
        editor.update(cx, |editor, cx| {
            let selection = editor.document.selection().primary();
            let matches = &editor.search_highlights().matches;
            let Some(index) = step_index(matches, selection.from(), selection.to(), backward)
            else {
                return;
            };
            let range = matches[index].clone();
            editor.set_active_match(Some(index), cx);
            editor.select_range(range, cx);
        });
        cx.notify();
    }

    /// Alt+Enter: all matches become selections (multi-cursor), focus goes to the editor.
    pub(in crate::ui::find_bar) fn select_all_matches(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.editor() else {
            return;
        };
        let (ranges, primary) = {
            let highlights = editor.read(cx).search_highlights();
            (highlights.matches.clone(), highlights.active.unwrap_or(0))
        };
        if ranges.is_empty() {
            return;
        }
        editor.update(cx, |editor, cx| editor.select_ranges(ranges, primary, cx));
        window.focus(&editor.read(cx).focus_handle);
    }

    // --- Replace ---

    /// Replaces the current match if exactly that one is selected, then moves to the next;
    /// otherwise just moves to the next.
    pub(in crate::ui::find_bar) fn replace_next(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else {
            return;
        };
        let query = self.search_query(cx);
        if query.is_empty() {
            return;
        }
        let replacement = self.replacement.read(cx).text();
        let edit = {
            let editor = editor.read(cx);
            let selection = editor.document.selection().primary();
            let highlights = editor.search_highlights();
            highlights
                .active
                .and_then(|i| highlights.matches.get(i))
                .filter(|m| m.start == selection.from() && m.end == selection.to())
                .and_then(|m| {
                    let text =
                        replacement_for(editor.document.text(), &query, m.clone(), &replacement)?;
                    Some((m.clone(), text))
                })
        };
        match edit {
            Some((range, text)) => {
                // The next match gets selected once the recalculation after the edit finishes.
                self.select_from = Some(range.start + text.chars().count());
                editor.update(cx, |editor, cx| {
                    editor.replace_ranges(vec![(range, text)], cx)
                });
            }
            None => self.step(false, cx),
        }
    }

    /// Replaces all matches in a single edit (one undo step). Computed in the background; if the
    /// document changed in the meantime or the tab changed, does nothing.
    pub(in crate::ui::find_bar) fn replace_all(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else {
            return;
        };
        let query = self.search_query(cx);
        if query.is_empty() {
            return;
        }
        let replacement = self.replacement.read(cx).text();
        let text = editor.read(cx).document.text().clone();
        let editor_id = editor.entity_id();
        let edits_before = self.edits;
        let job = cx.background_spawn(async move {
            flux_search::replace_all(&text, &query, &replacement, &AtomicBool::new(false))
        });
        self.replace_task = Some(cx.spawn(async move |this, cx| {
            let edits = job.await;
            this.update(cx, |this, cx| {
                let Some(editor) = this.editor().filter(|e| e.entity_id() == editor_id) else {
                    return;
                };
                if this.edits != edits_before {
                    return;
                }
                match edits {
                    Ok(edits) if edits.is_empty() => {}
                    Ok(edits) => {
                        let message = replaced_label(edits.len());
                        editor.update(cx, |editor, cx| {
                            editor.replace_ranges(edits, cx);
                            editor.show_status(message.into(), cx);
                        });
                    }
                    Err(error) => {
                        this.status = Status::Error(error.message.into());
                        cx.notify();
                    }
                }
            })
            .ok();
        }));
    }

    // --- Bar ---

    /// Escape (in the bar or in the editor), ×: removes the highlighting and returns focus to the
    /// editor (the selection stays on the last current match).
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_open(false);
        self.cancel_search();
        if let Some(editor) = self.editor() {
            editor.update(cx, |editor, cx| editor.clear_search_highlights(cx));
            window.focus(&editor.read(cx).focus_handle);
        }
        cx.notify();
    }

    pub(in crate::ui::find_bar) fn toggle_replace(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_replace_open(!self.replace_open, true);
        if !self.replace_open && self.replacement.focus_handle(cx).is_focused(window) {
            window.focus(&self.query.focus_handle(cx));
        }
        cx.notify();
    }

    /// Tab: switches between the query and replace fields (if replace is open).
    pub(in crate::ui::find_bar) fn focus_next_field(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.replace_open {
            return;
        }
        let target = if self.query.focus_handle(cx).is_focused(window) {
            self.replacement.clone()
        } else {
            self.query.clone()
        };
        target.update(cx, |input, cx| input.select_all(cx));
        window.focus(&target.focus_handle(cx));
    }

    pub(in crate::ui::find_bar) fn toggle_option(
        &mut self,
        option: fn(&mut Self) -> &mut bool,
        cx: &mut Context<Self>,
    ) {
        let flag = option(self);
        *flag = !*flag;
        self.search(SearchMode::Incremental, cx);
        cx.notify();
    }

    /// What to show after the toggles: the match counter or a query error.
    pub(in crate::ui::find_bar) fn counter(&self, cx: &App) -> Counter {
        match &self.status {
            Status::Idle => Counter::None,
            Status::Error(message) => Counter::Error(message.clone()),
            Status::Found { truncated } => {
                let (count, active) = self.editor().map_or((0, None), |editor| {
                    let highlights = editor.read(cx).search_highlights();
                    (highlights.matches.len(), highlights.active)
                });
                let label = counter_label(count, active, *truncated).into();
                if count == 0 {
                    Counter::Error(label)
                } else {
                    Counter::Found(label)
                }
            }
        }
    }
}
