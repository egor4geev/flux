use std::path::PathBuf;

use flux_dap::{BreakpointId, BreakpointStore};
use gpui::prelude::*;
use gpui::{
    App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, Pixels, Point,
    ScrollStrategy, Window,
};

use crate::debug::actions::{
    CloseList, EditBreakpoint, EnableBreakpoint, GoToBreakpoint, RemoveBreakpoint, SelectFirst,
    SelectLast, SelectNext, SelectPrevious,
};
use crate::debug::api::{BreakpointPlace, BreakpointsListEvent};
use crate::debug::model::breakpoint_rows::{BreakpointRow, rows};
use crate::debug::services::missing_files::missing;
use crate::debug::ui::breakpoints_list::OpenSettings;
use crate::debug::{BreakpointSettings, BreakpointsList, Debugger};

impl EventEmitter<BreakpointsListEvent> for BreakpointsList {}

impl Focusable for BreakpointsList {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl BreakpointsList {
    /// `at` — the caret's line: its breakpoint is the selected one.
    pub(crate) fn new(
        debugger: &Entity<Debugger>,
        at: Option<&BreakpointPlace>,
        cx: &mut Context<Self>,
    ) -> Self {
        let changed = cx.observe(debugger, |this, _, cx| this.refresh(cx));
        let rows = rows(debugger.read(cx));
        let here = |row: &&BreakpointRow| {
            at.is_some_and(|place| row.line == place.line && row.path == place.path)
        };
        let selected = rows.iter().find(here).or(rows.first()).map(|row| row.id);
        let mut this = Self {
            debugger: debugger.clone(),
            rows,
            selected,
            missing: Default::default(),
            looking: None,
            compact: false,
            asks_to_clear: false,
            settings: None,
            scroll: Default::default(),
            focus: cx.focus_handle(),
            _changed: changed,
        };
        this.show_selected();
        this.look_for_files(cx);
        this
    }

    pub(crate) fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// The breakpoints changed: the one next to a removed one is selected.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let was = self.index();
        self.rows = rows(self.debugger.read(cx));
        if self.index().is_none() {
            let next = was.map(|index| index.min(self.rows.len().saturating_sub(1)));
            let row = self.rows.get(next.unwrap_or_default());
            self.selected = row.map(|row| row.id);
        }
        if self.rows.is_empty() {
            self.asks_to_clear = false;
        }
        self.look_for_files(cx);
        cx.notify();
    }

    fn look_for_files(&mut self, cx: &mut Context<Self>) {
        let mut paths: Vec<PathBuf> = self.rows.iter().map(|row| row.path.clone()).collect();
        paths.dedup();
        self.looking = Some(cx.spawn(async move |this, cx| {
            let looking = cx
                .background_executor()
                .spawn(async move { missing(paths) });
            let missing = looking.await;
            this.update(cx, |this, cx| {
                if this.missing != missing {
                    this.missing = missing;
                    cx.notify();
                }
            })
            .ok();
        }));
    }

    pub(in crate::debug::ui::breakpoints_list) fn index(&self) -> Option<usize> {
        let selected = self.selected?;
        self.rows.iter().position(|row| row.id == selected)
    }

    fn show_selected(&self) {
        if let Some(index) = self.index() {
            self.scroll.scroll_to_item(index, ScrollStrategy::Top);
        }
    }

    pub(in crate::debug::ui::breakpoints_list) fn select(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        let last = self.rows.len().saturating_sub(1);
        self.selected = self.rows.get(index.min(last)).map(|row| row.id);
        self.show_selected();
        cx.notify();
    }

    pub(in crate::debug::ui::breakpoints_list) fn change(
        &mut self,
        how: impl FnOnce(&mut BreakpointStore) -> bool,
        cx: &mut Context<Self>,
    ) {
        self.debugger
            .update(cx, |debugger, cx| debugger.change_breakpoints(how, cx));
    }

    /// To the code; a file that is no more has none.
    pub(in crate::debug::ui::breakpoints_list) fn open(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        let row = self.rows.get(index);
        if let Some(row) = row.filter(|row| !self.missing.contains(&row.path)) {
            cx.emit(BreakpointsListEvent::Open(BreakpointPlace {
                path: row.path.clone(),
                line: row.line,
            }));
        }
    }

    pub(in crate::debug::ui::breakpoints_list) fn flip(
        &mut self,
        id: BreakpointId,
        cx: &mut Context<Self>,
    ) {
        let enabled = |row: &&BreakpointRow| row.id == id && row.enabled;
        let enabled = self.rows.iter().any(|row| enabled(&row));
        self.change(|breakpoints| breakpoints.enable(id, !enabled), cx);
    }

    /// The settings of a row's breakpoint, their corner at `position`.
    pub(in crate::debug::ui::breakpoints_list) fn edit(
        &mut self,
        index: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select(index, cx);
        let Some(row) = self.rows.get(index) else {
            return;
        };
        let place = BreakpointPlace {
            path: row.path.clone(),
            line: row.line,
        };
        let debugger = self.debugger.clone();
        let view = cx.new(|cx| BreakpointSettings::new(&debugger, place, None, window, cx));
        let closed = cx.subscribe_in(&view, window, |this, view, _: &DismissEvent, window, cx| {
            let open = this.settings.as_ref();
            if open.is_some_and(|open| open.view == *view) {
                // A press outside the list has taken the focus away already.
                let focused = view.focus_handle(cx).contains_focused(window, cx);
                this.settings = None;
                if focused {
                    window.focus(&this.focus);
                }
                cx.notify();
            }
        });
        view.read(cx).focus_field(window, cx);
        self.settings = Some(OpenSettings {
            view,
            position,
            _closed: closed,
        });
        cx.notify();
    }

    pub(in crate::debug::ui::breakpoints_list) fn ask_to_clear(
        &mut self,
        ask: bool,
        cx: &mut Context<Self>,
    ) {
        self.asks_to_clear = ask;
        cx.notify();
    }

    pub(in crate::debug::ui::breakpoints_list) fn clear(&mut self, cx: &mut Context<Self>) {
        self.asks_to_clear = false;
        self.change(BreakpointStore::clear, cx);
    }

    /// The keys; while the settings are open they are the settings'.
    pub(in crate::debug::ui::breakpoints_list) fn with_keys(
        &self,
        root: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        if self.settings.is_some() {
            return root;
        }
        root.key_context("BreakpointsList")
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| {
                this.select(this.index().map_or(0, |index| index + 1), cx)
            }))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| {
                this.select(this.index().unwrap_or_default().saturating_sub(1), cx)
            }))
            .on_action(cx.listener(|this, _: &SelectFirst, _, cx| this.select(0, cx)))
            .on_action(cx.listener(|this, _: &SelectLast, _, cx| this.select(usize::MAX, cx)))
            .on_action(cx.listener(|this, _: &GoToBreakpoint, _, cx| {
                if this.asks_to_clear {
                    this.clear(cx);
                } else if let Some(index) = this.index() {
                    this.open(index, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &EnableBreakpoint, _, cx| {
                if let Some(id) = this.selected {
                    this.flip(id, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &EditBreakpoint, window, cx| {
                if let Some(index) = this.index() {
                    let position = this.row_corner(index);
                    this.edit(index, position, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &RemoveBreakpoint, _, cx| {
                if let Some(id) = this.selected {
                    this.change(|breakpoints| breakpoints.remove(id), cx);
                }
            }))
            .on_action(cx.listener(|this, _: &CloseList, _, cx| {
                if this.asks_to_clear {
                    this.ask_to_clear(false, cx);
                } else {
                    cx.emit(BreakpointsListEvent::Close);
                }
            }))
    }
}
