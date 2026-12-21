use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use flux_search::{BufferMatches, QueryError, SearchQuery, find_all, replacement_for};
use gpui::prelude::*;
use gpui::{
    Action, App, AppContext, ClickEvent, Context, Entity, FocusHandle, Focusable, Render, Window,
    div, px,
};

use crate::base::components::{self as ui, GAP, ICON_BUTTON_SIZE};
use crate::base::icons::{IconName, icon};
use crate::base::input::{InputEvent, TextInput};
use crate::base::motion;
use crate::base::theme::{self, Theme};
use crate::editor::ui::find_bar::{
    Counter, DeployReplace, Dismiss, FindBar, FocusNextField, ReplaceAll, ReplaceNext, SearchMode,
    SelectAllMatches, SelectNextMatch, SelectPreviousMatch, Status, ToggleCaseSensitive,
    ToggleRegex, ToggleWholeWord, counter_label, escape_regex, exact_match, match_around,
    next_match, replaced_label, step_index,
};
use crate::editor::{Editor, EditorEvent};
use crate::i18n::tr;

/// Width of the query and replace fields.
const INPUT_WIDTH: f32 = 380.;

/// A query error message is no wider than this.
const COUNTER_MAX_WIDTH: f32 = 320.;

impl FindBar {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = cx.new(|cx| TextInput::new(tr("Find"), cx).code().icon(IconName::Search));
        let replacement = cx.new(|cx| {
            TextInput::new(tr("Replace"), cx)
                .code()
                .icon(IconName::Replace)
        });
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
    fn revealed(&self) -> (f32, f32) {
        let (from, to, since) = self.reveal;
        let (t, _) = motion::SMOOTH.at(since.elapsed());
        (t, motion::lerp(from, to, t))
    }

    /// How far the Replace row's unfolding has come (0 → 1) and how much of it shows.
    fn replace_revealed(&self) -> (f32, f32) {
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
            EditorEvent::SelectionsChanged | EditorEvent::Saved | EditorEvent::SaveFailed(_) => {}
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
                // (Enter / ⌘G and the match after a replace glide, `crate::base::motion`).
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
    fn step(&mut self, backward: bool, cx: &mut Context<Self>) {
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
    fn select_all_matches(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
    fn replace_next(&mut self, cx: &mut Context<Self>) {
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
    fn replace_all(&mut self, cx: &mut Context<Self>) {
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

    fn toggle_replace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_replace_open(!self.replace_open, true);
        if !self.replace_open && self.replacement.focus_handle(cx).is_focused(window) {
            window.focus(&self.query.focus_handle(cx));
        }
        cx.notify();
    }

    /// Tab: switches between the query and replace fields (if replace is open).
    fn focus_next_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    fn toggle_option(&mut self, option: fn(&mut Self) -> &mut bool, cx: &mut Context<Self>) {
        let flag = option(self);
        *flag = !*flag;
        self.search(SearchMode::Incremental, cx);
        cx.notify();
    }

    /// What to show after the toggles: the match counter or a query error.
    fn counter(&self, cx: &App) -> Counter {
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

impl Render for FindBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        // Tooltips show shortcuts as if focus were in the field: they are correct when focus is in
        // the text, too.
        let query_focus = self.query.focus_handle(cx);
        let replace_focus = self.replacement.focus_handle(cx);
        let tip = |label: &'static str, action: &dyn Action, focus: &FocusHandle| {
            ui::tooltip(label, ui::shortcut_in(action, focus, window, cx))
        };
        let row = || div().flex().items_center().gap_1p5();
        let counter = match self.counter(cx) {
            Counter::None => None,
            Counter::Found(label) => Some(ui::badge(label, ui.accent_text).into_any_element()),
            Counter::Error(message) => Some(
                div()
                    .flex_none()
                    .max_w(px(COUNTER_MAX_WIDTH))
                    .flex()
                    .items_center()
                    .gap_1()
                    .text_color(ui.error)
                    .child(icon(IconName::Warning, ui.error).size(px(13.)))
                    .child(div().min_w_0().truncate().child(message))
                    .into_any_element(),
            ),
        };
        let (replace_t, replace_shown) = self.replace_revealed();
        let find_row = row()
            .child(
                chevron_button("toggle-replace", replace_shown, ui)
                    .tooltip(tip(tr("Toggle Replace"), &DeployReplace, &query_focus))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.toggle_replace(window, cx)
                    })),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(INPUT_WIDTH))
                    .child(self.query.clone()),
            )
            .child(
                ui::toggle_button("case", IconName::CaseSensitive, self.case_sensitive, ui)
                    .tooltip(tip(tr("Match Case"), &ToggleCaseSensitive, &query_focus))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.toggle_option(|this| &mut this.case_sensitive, cx)
                    })),
            )
            .child(
                ui::toggle_button("word", IconName::WholeWord, self.whole_word, ui)
                    .tooltip(tip(tr("Whole Word"), &ToggleWholeWord, &query_focus))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.toggle_option(|this| &mut this.whole_word, cx)
                    })),
            )
            .child(
                ui::toggle_button("regex", IconName::Regex, self.regex, ui)
                    .tooltip(tip(tr("Regular Expression"), &ToggleRegex, &query_focus))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.toggle_option(|this| &mut this.regex, cx)
                    })),
            )
            .child(div().flex_none().w(px(2.)))
            .children(counter)
            .child(
                ui::icon_button("previous", IconName::ArrowUp, ui)
                    .tooltip(tip(
                        tr("Previous Match"),
                        &SelectPreviousMatch,
                        &query_focus,
                    ))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.step(true, cx))),
            )
            .child(
                ui::icon_button("next", IconName::ArrowDown, ui)
                    .tooltip(tip(tr("Next Match"), &SelectNextMatch, &query_focus))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.step(false, cx))),
            )
            .child(div().flex_1())
            .child(
                ui::icon_button("close", IconName::Close, ui)
                    .tooltip(tip(tr("Close"), &Dismiss, &query_focus))
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, window, cx| this.close(window, cx)),
                    ),
            );
        let replace_row = (self.replace_open || replace_shown > 0.).then(|| {
            row()
                // Nothing under the chevron: the fields are stacked one under the other.
                .child(div().flex_none().w(px(ICON_BUTTON_SIZE)))
                .child(
                    div()
                        .key_context("ReplaceField")
                        .flex_none()
                        .w(px(INPUT_WIDTH))
                        .child(self.replacement.clone()),
                )
                .child(
                    ui::icon_button("replace", IconName::Replace, ui)
                        .tooltip(tip(tr("Replace"), &ReplaceNext, &replace_focus))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.replace_next(cx))),
                )
                .child(
                    ui::icon_button("replace-all", IconName::ReplaceAll, ui)
                        .tooltip(tip(tr("Replace All"), &ReplaceAll, &replace_focus))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.replace_all(cx))),
                )
        });
        // Unfolding or folding, the row shows within a clip that grows from nothing (the gap above
        // it included), so the text below moves with it instead of jumping a row; folded, it takes
        // no input.
        let replace_row = replace_row.map(|replace_row| {
            if replace_t >= 1. {
                return replace_row.into_any_element();
            }
            window.request_animation_frame();
            let height = self.replace_height.clone();
            let gap = 0.375 * f32::from(window.rem_size());
            let unfolding = div()
                .relative()
                .flex_none()
                .pt(px(gap))
                .child(replace_row)
                .child(
                    gpui::canvas(
                        move |bounds, window, _| {
                            let measured = f32::from(bounds.size.height);
                            if height.replace(measured) != measured {
                                window.request_animation_frame();
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full(),
                )
                .opacity(replace_shown.clamp(0., 1.));
            let clip = div()
                .relative()
                .flex_none()
                .flex()
                .flex_col()
                .overflow_hidden()
                .mt(px(-gap))
                .h(px(self.replace_height.get() * replace_shown))
                .child(unfolding);
            if self.replace_open {
                clip.into_any_element()
            } else {
                motion::inert(clip).into_any_element()
            }
        });

        let bar =
            div()
                .key_context("FindBar")
                .relative()
                .flex_none()
                .flex()
                .flex_col()
                .gap_1p5()
                .px_2()
                .py_2()
                .font_family(theme::UI_FONT)
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.foreground)
                .on_action(cx.listener(|this, _: &SelectNextMatch, _, cx| this.step(false, cx)))
                .on_action(cx.listener(|this, _: &SelectPreviousMatch, _, cx| this.step(true, cx)))
                .on_action(cx.listener(|this, _: &SelectAllMatches, window, cx| {
                    this.select_all_matches(window, cx)
                }))
                .on_action(cx.listener(|this, _: &Dismiss, window, cx| this.close(window, cx)))
                .on_action(cx.listener(|this, _: &FocusNextField, window, cx| {
                    this.focus_next_field(window, cx)
                }))
                .on_action(cx.listener(|this, _: &ToggleCaseSensitive, _, cx| {
                    this.toggle_option(|this| &mut this.case_sensitive, cx)
                }))
                .on_action(cx.listener(|this, _: &ToggleWholeWord, _, cx| {
                    this.toggle_option(|this| &mut this.whole_word, cx)
                }))
                .on_action(cx.listener(|this, _: &ToggleRegex, _, cx| {
                    this.toggle_option(|this| &mut this.regex, cx)
                }))
                .on_action(cx.listener(|this, _: &ReplaceNext, _, cx| this.replace_next(cx)))
                .on_action(cx.listener(|this, _: &ReplaceAll, _, cx| this.replace_all(cx)))
                .child(find_row)
                .children(replace_row)
                // The divider under the bar runs from edge to edge of the island, inset from the
                // rounded corners.
                .child(
                    div()
                        .absolute()
                        .left(px(GAP))
                        .right(px(GAP))
                        .bottom_0()
                        .h(px(1.))
                        .bg(ui.divider),
                )
                // Its height, for the slide (the first slide starts from the frame that measured it).
                .child({
                    let height = self.height.clone();
                    gpui::canvas(
                        move |bounds, window, _| {
                            let measured = f32::from(bounds.size.height);
                            if height.replace(measured) != measured {
                                window.request_animation_frame();
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full()
                });
        // Sliding down from under the tabs: the room it takes grows, the bar comes down within it,
        // fading in over the first half; closing, it slides back up. At rest, it lays out as is.
        let (t, shown) = self.revealed();
        if t >= 1. {
            return bar.into_any_element();
        }
        window.request_animation_frame();
        let height = self.height.get();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .overflow_hidden()
            .h(px(height * shown))
            .child(
                bar.opacity((shown / 0.5).clamp(0., 1.))
                    .transform_translate(px(0.), px(-height * (1. - shown))),
            )
            .into_any_element()
    }
}

/// [`ui::icon_button`] with a chevron that turns as the Replace row unfolds (`openness`, 0 → 1:
/// pointing right → down).
fn chevron_button(
    id: &'static str,
    openness: f32,
    colors: theme::UiColors,
) -> gpui::Stateful<gpui::Div> {
    // The same group as `ui::icon_button`'s: the icon lights up under the mouse.
    const GROUP: &str = "icon-button";
    div()
        .id(id)
        .group(GROUP)
        .flex_none()
        .size(px(ICON_BUTTON_SIZE))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(ui::RADIUS_SM))
        .cursor_pointer()
        .active(move |style| motion::press(style.bg(colors.pressed)))
        .hover(move |style| style.bg(colors.hover))
        .child(
            crate::base::icons::chevron(openness, colors.text_muted)
                .size(px(15.))
                .id("icon")
                .group_hover(GROUP, move |style| style.text_color(colors.foreground)),
        )
}
