use std::collections::{HashMap, HashSet};
use std::ops::Range;

use gpui::prelude::*;
use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, MouseButton, MouseDownEvent,
    Render, ScrollStrategy, UniformListScrollHandle, Window, div, px, uniform_list,
};

use crate::GitStore;
use crate::ui::stash::{
    Apply, Cancel, Pop, SelectFirst, SelectLast, SelectNext, SelectPrevious, StashPanel,
    StashPanelEvent,
};
use flux_base::components::{self as ui};
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::tr;
use flux_base::motion::{self, Disclosure};
use flux_base::theme::Theme;

impl EventEmitter<StashPanelEvent> for StashPanel {}

impl StashPanel {
    pub fn new(git: Entity<GitStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let _ = window;
        let subscriptions = vec![cx.observe(&git, |this, _, cx| this.reload(cx))];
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
            expanded: HashSet::new(),
            collapsed: HashSet::new(),
            disclosure: Disclosure::default(),
            files: HashMap::new(),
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
            || self
                .menu
                .as_ref()
                .is_some_and(|menu| menu.menu.focus_handle(cx).contains_focused(window, cx))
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
        let focused = self.focus_handle.contains_focused(window, cx)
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
        let hints = (focused && !self.rows.is_empty()).then(|| {
            div()
                .flex_none()
                .px_3()
                .pb_1p5()
                .child(ui::hint_bar(&[("↵", tr("diff")), ("⌫", tr("drop"))], ui).gap_3())
        });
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
                    .on_action(
                        cx.listener(|_, _: &Cancel, _, cx| cx.emit(StashPanelEvent::FocusEditor)),
                    )
                    .child(
                        div()
                            .id("stash-list")
                            .flex_1()
                            .min_h_0()
                            .pt_0p5()
                            .pb_2()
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
                    .children(hints),
            )
            // Apply / Pop when there is a stash to act on; the empty state has its own button.
            .when(!self.rows.is_empty(), |panel| {
                panel
                    .child(ui::divider(ui).mx(px(ui::GAP)))
                    .child(self.render_footer(cx))
            })
            .child(ContextMenu::slot(
                "stash-menu",
                self.menu.as_ref().map(|menu| (&menu.menu, menu.position)),
            ))
    }
}
