use std::path::Path;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, DismissEvent, DragMoveEvent, Entity, EventEmitter,
    FocusHandle, Focusable, FontWeight, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point,
    Render, ScrollHandle, Window, div, px,
};

use crate::GitStore;
use crate::api::GitWindowEvent;
use crate::log::{GitLogView, LogScope, relative_in_repo};
use crate::ui::window::{
    CloseTab, DraggedLogTab, GitWindow, HideWindow, Menu, MoveToEditor, TAB_HEIGHT, WindowTab,
    tab_face, tab_icon,
};
use flux_base::components::{self as ui, GAP, RADIUS_MD};
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::tab_strip::{self, NextTab, PrevTab, Room, TabStrip};
use flux_base::theme::{self, Theme, UiColors};

/// The strip of tabs: of the island, and of the big window.
const HEADER_HEIGHT: f32 = 38.;
const BIG_HEADER_HEIGHT: f32 = 46.;

const TAB_GROUP: &str = "git-window-tab";

impl EventEmitter<GitWindowEvent> for GitWindow {}

impl GitWindow {
    pub fn new(
        git: Entity<GitStore>,
        height: ui::BottomIslandHeight,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let tab_scroll = ScrollHandle::new();
        Self {
            git,
            tabs: Vec::new(),
            active: 0,
            height,
            resizing: false,
            focus_handle: cx.focus_handle(),
            tab_strip: TabStrip::new(tab_scroll.clone()),
            tab_scroll,
            drop_index: None,
            menu: None,
            big: false,
        }
    }

    /// Whether the tabs are shown in the big window ([`LogWindow`]) and not in the island: they lay
    /// out their details for the room, and the header has the way back.
    ///
    /// [`LogWindow`]: crate::ui::window::LogWindow
    pub(in crate::ui::window) fn set_big(&mut self, big: bool, cx: &mut Context<Self>) {
        self.big = big;
        for tab in &self.tabs {
            tab.view.update(cx, |view, cx| view.set_big(big, cx));
        }
        cx.notify();
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    pub fn active_view(&self) -> Option<Entity<GitLogView>> {
        self.tabs.get(self.active).map(|tab| tab.view.clone())
    }

    /// The repository log's tab, if it is here.
    pub fn log_view(&self, cx: &App) -> Option<Entity<GitLogView>> {
        self.tabs
            .iter()
            .map(|tab| tab.view.clone())
            .find(|view| *view.read(cx).scope() == LogScope::All)
    }

    fn index_of(&self, view: &Entity<GitLogView>) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.view == *view)
    }

    /// A new log of the repository (the Log tab) at the start.
    pub fn new_log(
        &mut self,
        repo: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<GitLogView> {
        let git = self.git.clone();
        let view = cx.new(|cx| GitLogView::new(git, repo, LogScope::All, window, cx));
        self.add_view(view.clone(), Some(0), window, cx);
        view
    }

    /// A history tab of a file (absolute path) or its lines; an open one for the same is reused.
    /// `None` — the file isn't in a repository.
    pub fn show_history(
        &mut self,
        path: &Path,
        lines: Option<(u32, u32)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<GitLogView>> {
        let (repo, relative) = relative_in_repo(self.git.read(cx), path)?;
        let scope = match lines {
            Some((start, end)) => LogScope::Lines {
                path: relative,
                start: start.min(end),
                end: start.max(end),
            },
            None => LogScope::File { path: relative },
        };
        if let Some(index) = self
            .tabs
            .iter()
            .position(|tab| *tab.view.read(cx).scope() == scope && tab.view.read(cx).repo() == repo)
        {
            self.activate(index, window, cx);
            return Some(self.tabs[index].view.clone());
        }
        let git = self.git.clone();
        let view = cx.new(|cx| GitLogView::new(git, repo, scope, window, cx));
        self.add_view(view.clone(), None, window, cx);
        Some(view)
    }

    /// Adds a tab (a new one, or one moved back from the editor area) at `index` (by default, at the
    /// end) and focuses it.
    pub fn add_view(
        &mut self,
        view: Entity<GitLogView>,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        view.update(cx, |view, cx| view.set_big(self.big, cx));
        let subscription = cx.observe(&view, |_, _, cx| cx.notify());
        let index = index.unwrap_or(self.tabs.len()).min(self.tabs.len());
        self.tabs.insert(
            index,
            WindowTab {
                view,
                _subscription: subscription,
            },
        );
        self.activate(index, window, cx);
    }

    /// Takes a tab out (it moves to the editor area). `false` if it isn't here.
    pub fn remove_view(&mut self, view: &Entity<GitLogView>, cx: &mut Context<Self>) -> bool {
        let Some(index) = self.index_of(view) else {
            return false;
        };
        self.tabs.remove(index);
        view.update(cx, |view, cx| view.set_big(false, cx));
        if index < self.active || self.active >= self.tabs.len() {
            self.active = self.active.saturating_sub(1);
        }
        cx.notify();
        true
    }

    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.active_view() {
            Some(view) => window.focus(&view.focus_handle(cx)),
            None => window.focus(&self.focus_handle),
        }
    }

    pub fn contains_focus(&self, window: &Window, cx: &App) -> bool {
        self.focus_handle.contains_focused(window, cx)
            || self
                .tabs
                .iter()
                .any(|tab| tab.view.read(cx).contains_focus(window, cx))
            || self
                .menu
                .as_ref()
                .is_some_and(|menu| menu.menu.focus_handle(cx).is_focused(window))
    }

    pub fn activate_view(
        &mut self,
        view: &Entity<GitLogView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(index) = self.index_of(view) {
            self.activate(index, window, cx);
        }
    }

    fn activate(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(index) else {
            return;
        };
        self.active = index;
        // Into view, gliding (`TabStrip::reveal`).
        self.tab_strip.reveal(index);
        window.focus(&tab.view.focus_handle(cx));
        cx.notify();
    }

    fn cycle(&mut self, step: isize, window: &mut Window, cx: &mut Context<Self>) {
        let len = self.tabs.len() as isize;
        if len > 0 {
            let index = (self.active as isize + step).rem_euclid(len) as usize;
            self.activate(index, window, cx);
        }
    }

    /// Closes a history tab (the Log tab stays: it has no ×, and ⌘W skips it).
    fn close_tab(
        &mut self,
        view: &Entity<GitLogView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if *view.read(cx).scope() == LogScope::All {
            return;
        }
        let had_focus = self.contains_focus(window, cx);
        self.remove_view(view, cx);
        if self.tabs.is_empty() {
            return cx.emit(GitWindowEvent::Empty);
        }
        if had_focus {
            self.activate(self.active, window, cx);
        }
    }

    fn secondary_click(
        &mut self,
        index: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.activate(index, window, cx);
        let closable = self
            .tabs
            .get(index)
            .is_some_and(|tab| *tab.view.read(cx).scope() != LogScope::All);
        let menu = cx.new(|cx| {
            ContextMenu::new(window, cx)
                .entry(tr("Move to Editor"), MoveToEditor)
                .separator()
                .entry_if(closable, tr("Close"), CloseTab)
        });
        let focus = menu.focus_handle(cx);
        let subscriptions = [
            cx.subscribe_in(&menu, window, |this, menu, _: &DismissEvent, window, cx| {
                this.close_menu(menu, window, cx)
            }),
            cx.on_focus_out(&focus, window, {
                let menu = menu.clone();
                move |this, _, window, cx| this.close_menu(&menu, window, cx)
            }),
        ];
        window.focus(&focus);
        self.menu = Some(Menu {
            menu,
            position,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    fn close_menu(
        &mut self,
        menu: &Entity<ContextMenu>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.menu.as_ref().is_none_or(|open| open.menu != *menu) {
            return;
        }
        let had_focus = menu.focus_handle(cx).contains_focused(window, cx);
        self.menu = None;
        if had_focus {
            self.focus(window, cx);
        }
        cx.notify();
    }

    // --- Dragging tabs ---

    fn drag_over_tab(
        &mut self,
        index: usize,
        event: &DragMoveEvent<DraggedLogTab>,
        cx: &mut Context<Self>,
    ) {
        let position = event.event.position;
        if !event.bounds.contains(&position) {
            return;
        }
        let after = position.x > event.bounds.center().x;
        self.set_drop_index(Some(index + usize::from(after)), cx);
    }

    fn set_drop_index(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        if self.drop_index != index {
            self.drop_index = index;
            cx.notify();
        }
    }

    fn drop_tab(&mut self, dragged: &DraggedLogTab, window: &mut Window, cx: &mut Context<Self>) {
        let index = self.drop_index.take().unwrap_or(self.tabs.len());
        // The tabs are at once where the drop put them.
        self.tab_strip.settle();
        cx.notify();
        let view = dragged.view.clone();
        let Some(from) = self.index_of(&view) else {
            return cx.emit(GitWindowEvent::MoveToPanel { view, index });
        };
        let to = if from < index { index - 1 } else { index };
        let tab = self.tabs.remove(from);
        self.tabs.insert(to.min(self.tabs.len()), tab);
        self.activate(to.min(self.tabs.len() - 1), window, cx);
    }

    // --- Display ---

    fn render_header(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let drop_index = self.drop_index.filter(|_| cx.has_active_drag());
        let faces = self
            .tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| {
                let view = tab.view.read(cx);
                let is_log = *view.scope() == LogScope::All;
                let face = tab_face(view.title(), is_log, index == self.active, ui);
                (tab.view.entity_id(), face)
            })
            .collect();
        self.tab_strip.prepare(faces, window);
        let count = self.tabs.len();
        // One element per tab (the scroll handle counts them): it glides and pops in, and the tabs
        // part where a dragged one would land.
        let tabs: Vec<AnyElement> = (0..count)
            .map(|index| {
                let room = Room::at(index, count, drop_index);
                let id = self.tabs[index].view.entity_id();
                self.tab_strip.tab(id, room, self.render_tab(index, cx))
            })
            .collect();
        // The highlight of the active tab and the marker of a dragged one, behind the tabs.
        let highlight = self.tab_strip.highlight(
            self.active_view().map(|view| view.entity_id()),
            drop_index,
            RADIUS_MD,
            ui,
        );
        // The tabs take what they need and scroll when they don't fit.
        let strip = div()
            .id("git-window-tabs")
            .flex_initial()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .gap_1()
            .overflow_x_scroll()
            .track_scroll(&self.tab_scroll)
            .children(tabs)
            .children(self.tab_strip.ghosts(window));
        let tail = div()
            .id("git-window-tail")
            .flex_1()
            .h_full()
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<DraggedLogTab>, _, cx| {
                    if event.bounds.contains(&event.event.position) {
                        this.set_drop_index(Some(this.tabs.len()), cx);
                    }
                }),
            );
        div()
            .id("git-window-header")
            .flex_none()
            .h(px(if self.big {
                BIG_HEADER_HEIGHT
            } else {
                HEADER_HEIGHT
            }))
            .pl(px(if self.big { 12. } else { GAP }))
            .pr(px(if self.big { 12. } else { GAP - 2. }))
            .flex()
            .items_center()
            .gap_1()
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<DraggedLogTab>, _, cx| {
                    if !event.bounds.contains(&event.event.position) {
                        this.set_drop_index(None, cx);
                    }
                }),
            )
            .on_drop(cx.listener(|this, dragged: &DraggedLogTab, window, cx| {
                this.drop_tab(dragged, window, cx)
            }))
            .child(highlight)
            .child(strip)
            .child(tail)
            .children(self.header_buttons(ui, cx))
    }

    /// What the header does with the whole window: into a big one and back, out of sight.
    fn header_buttons(&self, ui: UiColors, cx: &mut Context<Self>) -> [AnyElement; 2] {
        if self.big {
            return [
                ui::icon_button("git-window-dock", IconName::SplitDown, ui)
                    .tooltip(ui::tooltip(tr("Put Back under the Editor"), None))
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(GitWindowEvent::Dock)))
                    .into_any_element(),
                ui::icon_button("git-window-close", IconName::Close, ui)
                    .tooltip(ui::tooltip(tr("Close"), Some("⎋".into())))
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(HideWindow), cx))
                    .into_any_element(),
            ];
        }
        [
            ui::icon_button("git-window-enlarge", IconName::Fit, ui)
                .tooltip(ui::tooltip(tr("Open in a Big Window"), None))
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(GitWindowEvent::Enlarge)))
                .into_any_element(),
            ui::icon_button("git-window-hide", IconName::Minus, ui)
                .tooltip(ui::tooltip(
                    tr("Hide"),
                    ui::shortcut_for(&crate::ToggleGitWindow, cx),
                ))
                .on_click(|_, window, cx| window.dispatch_action(Box::new(HideWindow), cx))
                .into_any_element(),
        ]
    }

    fn render_tab(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let active = index == self.active;
        let view = self.tabs[index].view.clone();
        let (title, tooltip, is_log) = {
            let view = view.read(cx);
            (view.title(), view.tooltip(), *view.scope() == LogScope::All)
        };
        let dragged = DraggedLogTab {
            view: view.clone(),
            title: title.clone(),
        };
        // The × of an inactive tab fades in under the pointer.
        let close = (!is_log).then(|| {
            let view = view.clone();
            let close = div()
                .id("close")
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(ui::RADIUS_XS))
                .hover(move |style| style.bg(ui.pressed))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.close_tab(&view, window, cx)
                }))
                .child(icon(IconName::Close, ui.dim).size(px(12.)));
            div()
                .relative()
                .flex_none()
                .size(px(18.))
                .child(tab_strip::close_reveal(close, active, TAB_GROUP))
        });
        let (activate, middle) = (view.clone(), view.clone());
        div()
            .id(("git-window-tab", view.entity_id()))
            .group(TAB_GROUP)
            .relative()
            .flex_none()
            .h(px(TAB_HEIGHT))
            .pl_2()
            .when(is_log, |tab| tab.pr_2())
            .when(!is_log, |tab| tab.pr_1())
            .flex()
            .items_center()
            .gap_1p5()
            .rounded(px(RADIUS_MD))
            .border_1()
            .border_color(gpui::transparent_black())
            .text_color(if active { ui.foreground } else { ui.text_muted })
            // The active tab's highlight is the strip's, gliding from tab to tab
            // (`TabStrip::highlight`).
            .when(active, |tab| tab.font_weight(FontWeight::MEDIUM))
            .when(!active, |tab| {
                tab.hover(|style| style.bg(ui.hover).text_color(ui.foreground))
            })
            .when_some(tooltip, |tab, tooltip| {
                tab.tooltip(ui::tooltip(tooltip, None))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    if let Some(index) = this.index_of(&activate) {
                        this.activate(index, window, cx)
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.secondary_click(index, event.position, window, cx)
                }),
            )
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(move |this, _: &MouseUpEvent, window, cx| {
                    this.close_tab(&middle, window, cx)
                }),
            )
            .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
            .on_drag_move(
                cx.listener(move |this, event: &DragMoveEvent<DraggedLogTab>, _, cx| {
                    this.drag_over_tab(index, event, cx)
                }),
            )
            .child(
                icon(
                    tab_icon(is_log),
                    if active { ui.foreground } else { ui.dim },
                )
                .size(px(13.)),
            )
            .child(div().whitespace_nowrap().child(title))
            .children(close)
            .into_any_element()
    }
}

impl Focusable for GitWindow {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self.active_view() {
            Some(view) => view.focus_handle(cx),
            None => self.focus_handle.clone(),
        }
    }
}

impl Render for GitWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        self.resizing &= cx.has_active_drag();
        let max_height =
            f32::from(window.viewport_size().height) * ui::BottomIslandHeight::MAX_SHARE;
        let height = self.height.get_within(max_height);
        let height_cell = self.height.clone();
        div()
            .key_context("GitWindow")
            .track_focus(&self.focus_handle)
            .relative()
            // The island's width: as a cached view (`Workspace::render_bottom_tool`) it is
            // laid out on its own.
            .w_full()
            .when(self.big, |window| {
                // The tone of the docked island, over the window's own.
                window.h_full().rounded(px(ui::RADIUS_XL)).bg(ui.island)
            })
            .when(!self.big, |window| window.h(px(height)))
            .flex()
            .flex_col()
            .font_family(theme::ui_font())
            .text_size(px(theme::TEXT_SM))
            .on_action(cx.listener(|this, _: &NextTab, window, cx| this.cycle(1, window, cx)))
            .on_action(cx.listener(|this, _: &PrevTab, window, cx| this.cycle(-1, window, cx)))
            .on_action(cx.listener(|this, _: &CloseTab, window, cx| {
                if let Some(view) = this.active_view() {
                    this.close_tab(&view, window, cx)
                }
            }))
            .on_drag_move(cx.listener(
                move |this, event: &DragMoveEvent<ui::DraggedBottomIslandEdge>, _, cx| {
                    let height = f32::from(event.bounds.bottom() - event.event.position.y)
                        - ui::resize_handle_center(ui::style(cx));
                    height_cell.set_within(height, max_height);
                    this.resizing = true;
                    cx.notify();
                },
            ))
            .child(self.render_header(window, cx))
            .child(ui::divider(ui))
            .child(div().flex_1().min_h_0().children(self.active_view()))
            .when(!self.big, |island| {
                island.child(ui::bottom_island_resize_handle(
                    "git-window-resize",
                    self.resizing,
                    ui::resize_handle_center(ui::style(cx)),
                    ui,
                ))
            })
            .child(ContextMenu::slot(
                "git-window-menu",
                self.menu.as_ref().map(|menu| (&menu.menu, menu.position)),
            ))
    }
}
