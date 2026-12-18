//! The course of a search: the bar opens with a query, the output is searched as it is typed
//! and as new output arrives, ⌘G steps through the matches, the bar closes.

use std::time::{Duration, Instant};

use flux_term::{GridPoint, SearchOptions};
use gpui::prelude::*;
use gpui::{App, AppContext, Context, Div, Entity, Focusable, Window};

use crate::base::find_bar;
use crate::base::icons::IconName;
use crate::base::input::{InputEvent, TextInput};
use crate::i18n::tr;
use crate::terminal::model::search::{match_at_or_above, step_index};
use crate::terminal::ui::search::{Mode, SearchState, Status};
use crate::terminal::ui::view::TerminalView;

/// A search after new output waits at least this long, and ten times as long as the last search
/// took, up to the maximum: a flood of output takes a bounded share of the UI thread.
const REFRESH_MIN: Duration = Duration::from_millis(150);

const REFRESH_MAX: Duration = Duration::from_millis(500);

/// ⌘F in the terminal (⌘R too): opens the bar with the selected text as the query, or, if focus
/// is already in the bar, selects the query.
pub fn deploy(view: &mut TerminalView, window: &mut Window, cx: &mut Context<TerminalView>) {
    let query = query_input(view, window, cx);
    let was_open = view.search.open;
    let focused_here = was_open && query.focus_handle(cx).is_focused(window);
    view.search.open = true;
    if !was_open {
        view.search.opened = Some(Instant::now());
        search_after_layout(view, window, cx);
    }
    let seed = if focused_here { None } else { seed(view) };
    let current = query.read(cx).text();
    if let Some(seed) = seed.filter(|seed| *seed != current) {
        // `Changed` starts the search as you type (once the bar has room, if it is opening).
        query.update(cx, |query, cx| query.set_text(&seed, cx));
    }
    query.update(cx, |query, cx| query.select_all(cx));
    window.focus(&query.focus_handle(cx));
    cx.notify();
}

/// New output while the bar is open: the matches are searched again a little later, since lines
/// move as the output scrolls. One search covers all the output that arrived meanwhile.
pub fn output_changed(view: &mut TerminalView, cx: &mut Context<TerminalView>) {
    if !view.search.open || view.search.opening || view.search.refresh.is_some() {
        return;
    }
    if view
        .search
        .searched
        .as_ref()
        .is_none_or(|(text, _)| text.is_empty())
    {
        return;
    }
    let delay = (view.search.last_duration * 10).clamp(REFRESH_MIN, REFRESH_MAX);
    view.search.refresh = Some(cx.spawn(async move |this, cx| {
        cx.background_executor().timer(delay).await;
        this.update(cx, |view, cx| {
            view.search.refresh = None;
            if view.search.open {
                search(view, Mode::Refresh, cx);
            }
        })
        .ok();
    }));
}

/// Search actions handled by the terminal (⌘F, ⌘R, ⌘G, ⇧⌘G).
pub fn actions(root: Div, cx: &mut Context<TerminalView>) -> Div {
    root.on_action(cx.listener(|view, _: &find_bar::Deploy, window, cx| deploy(view, window, cx)))
        .on_action(
            cx.listener(|view, _: &find_bar::DeployReplace, window, cx| deploy(view, window, cx)),
        )
        .on_action(
            cx.listener(|view, _: &find_bar::FindNext, window, cx| {
                find_next(view, true, window, cx)
            }),
        )
        .on_action(cx.listener(|view, _: &find_bar::FindPrevious, window, cx| {
            find_next(view, false, window, cx)
        }))
}

/// The query field, created on first use.
fn query_input(
    view: &mut TerminalView,
    window: &mut Window,
    cx: &mut Context<TerminalView>,
) -> Entity<TextInput> {
    if let Some(query) = &view.search.query {
        return query.clone();
    }
    let query = cx.new(|cx| TextInput::new(tr("Find"), cx).code().icon(IconName::Search));
    let subscription = cx.subscribe_in(&query, window, query_changed);
    view.search.query = Some(query.clone());
    view.search._query_subscription = Some(subscription);
    query
}

/// The query was edited: search as you type (unless it is the text just searched).
fn query_changed(
    view: &mut TerminalView,
    _: &Entity<TextInput>,
    event: &InputEvent,
    _: &mut Window,
    cx: &mut Context<TerminalView>,
) {
    match event {
        InputEvent::Changed => {
            if !view.search.opening && view.search.searched != current_query(view, cx) {
                search(view, Mode::Find, cx);
            }
        }
    }
}

fn current_query(view: &TerminalView, cx: &App) -> Option<(String, SearchOptions)> {
    let query = view.search.query.as_ref()?;
    Some((query.read(cx).text(), view.search.options()))
}

/// The query taken from the selection, if it is on one line; in regex mode, escaped so that it is
/// searched literally.
fn seed(view: &TerminalView) -> Option<String> {
    let text = view.terminal.selection_text()?;
    let text = text.trim_end();
    if text.is_empty() || text.contains(['\n', '\r']) {
        return None;
    }
    Some(if view.search.regex {
        find_bar::escape_regex(text)
    } else {
        text.to_string()
    })
}

/// Searches the scrollback and the screen for the query.
fn search(view: &mut TerminalView, mode: Mode, cx: &mut Context<TerminalView>) {
    let Some((text, options)) = current_query(view, cx) else {
        return;
    };
    view.search.refresh = None;
    view.search.searched = Some((text.clone(), options));
    if text.is_empty() {
        view.search.clear_results();
        return cx.notify();
    }
    let bottom = viewport_bottom(view);
    let origin = view
        .search
        .active_match()
        .map_or(bottom, |found| found.start);
    let previous = view.search.active;

    let started = Instant::now();
    let results = view.terminal.search(&text, options);
    view.search.last_duration = started.elapsed();
    match results {
        // The regex engine's message ("error building NFA") says little; as in Find in Files.
        Err(_) => {
            view.search.clear_results();
            view.search.status = Status::Error(tr("Invalid regular expression").into());
        }
        Ok(results) => {
            view.search.status = Status::Found {
                truncated: results.truncated,
            };
            let matches = results.matches;
            view.search.active = match mode {
                Mode::Find => match_at_or_above(&matches, origin),
                Mode::Refresh => previous
                    .filter(|_| !matches.is_empty())
                    .map(|index| index.min(matches.len() - 1))
                    .or_else(|| match_at_or_above(&matches, bottom)),
            };
            view.search.matches = matches;
            if mode == Mode::Find {
                reveal_active(view);
            }
        }
    }
    cx.notify();
}

/// ⌘G / ⇧⌘G: the match above (`up`) or below. With the bar closed, it opens without taking
/// focus, the query taken from the selection if there is none yet.
fn find_next(
    view: &mut TerminalView,
    up: bool,
    window: &mut Window,
    cx: &mut Context<TerminalView>,
) {
    if view.search.open {
        return step(view, up, cx);
    }
    let query = query_input(view, window, cx);
    if query.read(cx).is_empty() {
        let Some(seed) = seed(view) else {
            return;
        };
        query.update(cx, |query, cx| query.set_text(&seed, cx));
    }
    view.search.open = true;
    view.search.opened = Some(Instant::now());
    search_after_layout(view, window, cx);
    cx.notify();
}

/// The match above (`up`) or below the current one, wrapping around; it is scrolled into view.
pub(in crate::terminal::ui::search) fn step(
    view: &mut TerminalView,
    up: bool,
    cx: &mut Context<TerminalView>,
) {
    let len = view.search.matches.len();
    let index = match view.search.active {
        Some(active) => step_index(active, len, up),
        None => match_at_or_above(&view.search.matches, viewport_bottom(view)),
    };
    if index.is_none() {
        return;
    }
    view.search.active = index;
    // ⌘G / ↵: the view glides to the match (as `reveal_active` shows it).
    if let Some(found) = view.search.active_match() {
        view.glide_scroll(
            |terminal| {
                terminal.scroll_to(found.end);
                terminal.scroll_to(found.start);
            },
            cx,
        );
    }
    cx.notify();
}

/// Scrolls the scrollback so that the current match is visible: its end first, then its start, so
/// that a match taller than the view shows its beginning. At once (the query is being typed).
fn reveal_active(view: &mut TerminalView) {
    view.stop_scroll_glide();
    if let Some(found) = view.search.active_match() {
        view.terminal.scroll_to(found.end);
        view.terminal.scroll_to(found.start);
    }
}

/// The bar has just opened: it takes rows from the grid when it is first drawn, and a view scrolled
/// back then keeps its top line and loses rows at the bottom, while the lines of the screen may move
/// into the scrollback. So the first search waits until the grid has its new size: the first match
/// is the nearest one at or above the bottom of what is actually visible, and the matches are where
/// the element draws them. Next-frame callbacks run before the frame is drawn, hence two of them.
fn search_after_layout(
    view: &mut TerminalView,
    window: &mut Window,
    cx: &mut Context<TerminalView>,
) {
    view.search.opening = true;
    cx.on_next_frame(window, |_, window, cx| {
        cx.on_next_frame(window, |view, _, cx| {
            view.search.opening = false;
            if view.search.open {
                search(view, Mode::Find, cx);
            }
        });
    });
}

/// The last cell of the view as the user saw it (the last frame): the search starts from there,
/// upward.
fn viewport_bottom(view: &TerminalView) -> GridPoint {
    match view.layout {
        Some(layout) => GridPoint::new(
            layout.rows as i32 - 1 - layout.display_offset as i32,
            layout.columns.saturating_sub(1),
        ),
        None => GridPoint::new(i32::MAX, usize::MAX),
    }
}

/// Esc, ×: the bar closes, the highlighting goes away, focus returns to the terminal. The query
/// stays for the next ⌘F.
pub(in crate::terminal::ui::search) fn close(
    view: &mut TerminalView,
    window: &mut Window,
    cx: &mut Context<TerminalView>,
) {
    let search = &mut view.search;
    search.open = false;
    search.opened = None;
    search.opening = false;
    search.clear_results();
    search.refresh = None;
    search.searched = None;
    window.focus(&view.focus_handle);
    cx.notify();
}

pub(in crate::terminal::ui::search) fn toggle(
    view: &mut TerminalView,
    option: fn(&mut SearchState) -> &mut bool,
    cx: &mut Context<TerminalView>,
) {
    let flag = option(&mut view.search);
    *flag = !*flag;
    search(view, Mode::Find, cx);
}
