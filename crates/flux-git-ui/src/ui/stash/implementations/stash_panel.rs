use std::collections::{HashMap, HashSet};
use std::ops::Range;

use gpui::prelude::*;
use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, MouseButton, MouseDownEvent,
    Render, ScrollStrategy, UniformListScrollHandle, Window, div, px, uniform_list,
};

use super::rows_view::INSET;
use crate::GitStore;
use crate::model::stash::StashFiles;
use crate::ui::changed_files::{ChangedFiles, ChangedFilesEvent};
use crate::ui::stash::{
    Apply, Cancel, Pop, SelectFirst, SelectLast, SelectNext, SelectPrevious, ShowFileDiff,
    StashPanel, StashPanelEvent,
};
use flux_base::components::{self as ui};
use flux_base::context_menu::ContextMenu;
use flux_base::motion::{self, Disclosure};
use flux_base::theme::Theme;

impl EventEmitter<StashPanelEvent> for StashPanel {}

impl StashPanel {
    pub fn new(git: Entity<GitStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let files = cx.new(|cx| ChangedFiles::new(git.clone(), true, cx));
        let subscriptions = vec![
            cx.observe(&git, |this, _, cx| this.reload(cx)),
            cx.observe(&files, |_, _, cx| cx.notify()),
            // In a tab; the big window with the diff beside the panel takes this for itself.
            cx.subscribe_in(&files, window, |_, files, event, window, cx| {
                if let ChangedFilesEvent::Open(file) = event {
                    let (files, file) = (files.clone(), file.clone());
                    window.defer(cx, move |window, cx| {
                        files.update(cx, |files, cx| files.open_tab(&file, window, cx))
                    });
                }
            }),
        ];
        Self {
            git,
            focus_handle: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            active: false,
            lists: Vec::new(),
            loading: false,
            read_once: false,
            rows: Vec::new(),
            arrivals: HashMap::new(),
            selected: None,
            collapsed: HashSet::new(),
            disclosure: Disclosure::default(),
            shown: None,
            files_read: StashFiles::Loading,
            files,
            menu: None,
            _subscriptions: subscriptions,
        }
    }

    /// The tab is shown (its stashes are read now and follow the refs) or hidden.
    pub fn set_active(&mut self, active: bool, cx: &mut Context<Self>) {
        if self.active == active {
            return;
        }
        self.active = active;
        if active {
            self.reload(cx);
        }
    }

    /// Focus in the list; the first row is selected if nothing is.
    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle);
        if self.selected_index().is_none() && !self.rows.is_empty() {
            self.select_row(0, ScrollStrategy::Top, cx);
        }
    }

    pub fn contains_focus(&self, window: &Window, cx: &App) -> bool {
        self.focus_handle.contains_focused(window, cx)
            || self.files.read(cx).contains_focus(window, cx)
            || self
                .menu
                .as_ref()
                .is_some_and(|menu| menu.menu.focus_handle(cx).contains_focused(window, cx))
    }
}

impl StashPanel {
    /// "Show Diff": the chosen file of the stash in a tab.
    fn show_file_diff(&mut self, _: &ShowFileDiff, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = self.files.read(cx).chosen().cloned();
        if let Some(file) = chosen {
            self.files
                .update(cx, |files, cx| files.open_tab(&file, window, cx))
        }
    }
}

impl Focusable for StashPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for StashPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let focused = self.focus_handle.is_focused(window)
            || self
                .menu
                .as_ref()
                .is_some_and(|menu| menu.menu.focus_handle(cx).is_focused(window));
        // Arrivals that have unfolded are forgotten.
        self.arrivals
            .retain(|_, since| motion::running(*since, motion::SMOOTH));
        let list = if self.rows.is_empty() {
            self.render_empty(cx)
        } else {
            uniform_list(
                "stash-rows",
                self.rows.len(),
                cx.processor(move |this, range: Range<usize>, window, cx| {
                    range
                        .map(|index| this.render_row(index, focused, window, cx))
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(self.scroll.clone())
            .size_full()
            .into_any_element()
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .key_context("StashList")
                    .track_focus(&self.focus_handle)
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .on_action(cx.listener(|this, _: &SelectNext, _, cx| {
                        this.move_selection(|current, _| current.map_or(0, |i| i + 1), cx)
                    }))
                    .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| {
                        this.move_selection(
                            |current, _| current.map_or(0, |i| i.saturating_sub(1)),
                            cx,
                        )
                    }))
                    .on_action(
                        cx.listener(|this, _: &SelectFirst, _, cx| {
                            this.move_selection(|_, _| 0, cx)
                        }),
                    )
                    .on_action(cx.listener(|this, _: &SelectLast, _, cx| {
                        this.move_selection(|_, len| len - 1, cx)
                    }))
                    .on_action(cx.listener(Self::expand))
                    .on_action(cx.listener(Self::collapse))
                    .on_action(cx.listener(Self::open))
                    .on_action(
                        cx.listener(|this, _: &Apply, window, cx| this.apply(false, window, cx)),
                    )
                    .on_action(
                        cx.listener(|this, _: &Pop, window, cx| this.apply(true, window, cx)),
                    )
                    .on_action(cx.listener(Self::unstash_as_branch))
                    .on_action(cx.listener(Self::drop_stash))
                    .on_action(cx.listener(Self::clear))
                    .on_action(cx.listener(Self::refresh))
                    .on_action(cx.listener(Self::show_context_menu))
                    .on_action(cx.listener(Self::show_file_diff))
                    .on_action(
                        cx.listener(|_, _: &Cancel, _, cx| cx.emit(StashPanelEvent::FocusEditor)),
                    )
                    .child(
                        div()
                            .id("stash-list")
                            .flex_1()
                            .min_h_0()
                            .px(px(INSET))
                            .pt_0p5()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, window, _| window.focus(&this.focus_handle)),
                            )
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                                    this.secondary_click(None, event.position, window, cx)
                                }),
                            )
                            .child(list),
                    )
                    .when(!self.rows.is_empty(), |panel| {
                        panel.child(self.render_files(cx))
                    }),
            )
            // Apply / Pop when there is a stash to act on; the empty state has its own button.
            .when(!self.rows.is_empty(), |panel| {
                panel.child(ui::divider(ui)).child(self.render_footer(cx))
            })
            .child(ContextMenu::slot(
                "stash-menu",
                self.menu.as_ref().map(|menu| (&menu.menu, menu.position)),
            ))
    }
}
