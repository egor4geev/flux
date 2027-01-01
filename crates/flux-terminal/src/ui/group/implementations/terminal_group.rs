use std::path::PathBuf;
use std::time::Instant;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, AppContext, Axis, ClickEvent, Context, CursorStyle, Div, DragMoveEvent,
    ElementId, Entity, EventEmitter, FocusHandle, Focusable, Render, SharedString, Subscription,
    Task, Window, div, px, relative,
};

use crate::actions::{ClosePane, FocusNextPane, FocusPreviousPane, SplitDown, SplitRight};
use crate::api::{SpawnSpec, TerminalGroupEvent, TerminalViewEvent};
use crate::model::panes::Pane;
use crate::model::start_failure::StartFailure;
use crate::ui::failure_card::failure_card;
use crate::ui::group::{DraggedDivider, TerminalGroup, confirm_terminate};
use crate::ui::view::TerminalView;
use flux_base::motion::{self, TransitionExt};
use flux_base::theme::Theme;

/// Dragging a divider stops short of making a pane narrower or lower than this.
const MIN_PANE: f32 = 80.;

/// The grab area of a divider; the line runs through its middle.
const DIVIDER_HIT: f32 = 7.;

/// Hover group of a divider: its line lights up under the mouse.
const DIVIDER_GROUP: &str = "terminal-pane-divider";

/// How much of a pane that isn't the active one is seen.
const DIMMED: f32 = 0.62;

/// A pane a split adds slides in on this curve (that of [`motion::Appear::slide`]).
const PANE_APPEAR: motion::Curve = motion::BOUNCE;

impl EventEmitter<TerminalGroupEvent> for TerminalGroup {}

impl TerminalGroup {
    /// A tab with one terminal started in `cwd`; `root` is the project.
    pub fn spawn(
        cwd: Option<PathBuf>,
        root: Option<PathBuf>,
        window: &mut Window,
        cx: &mut App,
    ) -> std::io::Result<Entity<Self>> {
        let spec = SpawnSpec {
            cwd,
            ..SpawnSpec::default()
        };
        Self::spawn_with(spec, root, window, cx)
    }

    /// A tab with one terminal started as `spec` says (a plugin's command, part 8.2).
    pub fn spawn_with(
        spec: SpawnSpec,
        root: Option<PathBuf>,
        window: &mut Window,
        cx: &mut App,
    ) -> std::io::Result<Entity<Self>> {
        let view = TerminalView::spawn_with(spec, root.clone(), window, cx)?;
        Ok(cx.new(|cx| {
            let subscription = Self::subscribe(&view, window, cx);
            Self {
                panes: Some(Pane::Leaf(view.clone())),
                active: view.clone(),
                root,
                bell: false,
                resizing: false,
                name: None,
                failure: None,
                appeared: None,
                subscriptions: vec![(view.entity_id(), subscription)],
            }
        }))
    }

    fn subscribe(
        view: &Entity<TerminalView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Subscription {
        cx.subscribe_in(view, window, |this, view, event, window, cx| match event {
            TerminalViewEvent::TitleChanged => cx.emit(TerminalGroupEvent::TitleChanged),
            TerminalViewEvent::Bell => {
                if !view.focus_handle(cx).is_focused(window) {
                    this.bell = true;
                    cx.notify();
                }
                cx.emit(TerminalGroupEvent::Bell);
            }
            TerminalViewEvent::OpenLink(link) => {
                cx.emit(TerminalGroupEvent::OpenLink(link.clone()))
            }
            TerminalViewEvent::Exited => this.remove_pane(view, window, cx),
            // A plugin that started the program hears of it from the view itself; a tab's terminals
            // are never hosted elsewhere.
            TerminalViewEvent::ProcessEnded(_) | TerminalViewEvent::RestartRequested => {}
            TerminalViewEvent::Focused => {
                this.active = view.clone();
                this.bell = false;
                cx.emit(TerminalGroupEvent::TitleChanged);
                cx.notify();
            }
        })
    }

    /// The pane that has or last had focus.
    pub fn active_view(&self) -> Entity<TerminalView> {
        self.active.clone()
    }

    /// The panes in order: left to right, top to bottom.
    pub fn views(&self) -> Vec<Entity<TerminalView>> {
        let mut views = Vec::new();
        if let Some(panes) = &self.panes {
            panes.leaves(&mut views);
        }
        views
    }

    /// The tab label: the user's own name, else the command running in the active pane, else one running beside it,
    /// else the active pane's shell.
    pub fn title(&self, cx: &App) -> SharedString {
        if let Some(name) = &self.name {
            return name.clone();
        }
        let active = self.active.read(cx);
        if !active.is_running()
            && let Some(busy) = self.views().iter().find(|view| view.read(cx).is_running())
        {
            return busy.read(cx).label();
        }
        active.label()
    }

    /// Gives the tab a name of its own; an empty one brings the program's back.
    pub fn rename(&mut self, name: &str, cx: &mut Context<Self>) {
        let name = name.trim();
        self.name = (!name.is_empty()).then(|| name.to_string().into());
        cx.emit(TerminalGroupEvent::TitleChanged);
        cx.notify();
    }

    /// A command runs in one of the panes, as last read: the tab shows a dot.
    pub fn is_running(&self, cx: &App) -> bool {
        self.views().iter().any(|view| view.read(cx).is_running())
    }

    /// The active pane's directory, as last read (the tab's tooltip, the detail of tabs with the
    /// same name).
    pub fn cwd(&self, cx: &App) -> Option<PathBuf> {
        self.active.read(cx).cwd.clone()
    }

    /// Whether focus is in one of the panes.
    pub fn contains_focus(&self, window: &Window, cx: &App) -> bool {
        self.views()
            .iter()
            .any(|view| view.focus_handle(cx).contains_focused(window, cx))
    }

    /// Commands running in the panes (closing the tab would kill them).
    pub fn running_processes(&self, cx: &App) -> Vec<String> {
        self.views()
            .iter()
            .filter_map(|pane| pane.read(cx).running_process())
            .collect()
    }

    /// The bell rang in a pane since the tab was last looked at: the tab shows a mark.
    pub fn has_bell(&self) -> bool {
        self.bell
    }

    /// The tab was activated: the bell mark goes away.
    pub fn clear_bell(&mut self, cx: &mut Context<Self>) {
        if self.bell {
            self.bell = false;
            cx.notify();
        }
    }

    /// Asks before closing the whole tab if a command runs in it; `true` — close.
    pub fn confirm_close(&self, window: &mut Window, cx: &mut App) -> Task<bool> {
        confirm_terminate(&self.running_processes(cx), window, cx)
    }

    /// Splits the active pane: a new terminal to its right or below it, in its directory.
    pub fn split(&mut self, axis: Axis, window: &mut Window, cx: &mut Context<Self>) {
        let target = self.active_view();
        // The shell may stand in a folder that is gone already.
        let cwd = target.read(cx).cwd().filter(|cwd| cwd.is_dir());
        let cwd = cwd.or_else(|| self.root.clone());
        let view = match TerminalView::spawn(cwd, self.root.clone(), window, cx) {
            Ok(view) => view,
            Err(err) => {
                self.failure = Some((StartFailure::of(&err), axis));
                cx.emit(TerminalGroupEvent::ShellFailed(err.to_string().into()));
                return cx.notify();
            }
        };
        let Some(panes) = self.panes.as_mut() else {
            return;
        };
        if !panes.split(&target, &view, axis) {
            return;
        }
        self.failure = None;
        self.appeared = Some((view.entity_id(), axis, Instant::now()));
        let subscription = Self::subscribe(&view, window, cx);
        self.subscriptions.push((view.entity_id(), subscription));
        self.active = view.clone();
        self.mark_split(cx);
        window.focus(&view.focus_handle(cx));
        cx.emit(TerminalGroupEvent::TitleChanged);
        cx.notify();
    }

    /// The panes know whether they share the tab: their menus say what closes.
    fn mark_split(&self, cx: &mut Context<Self>) {
        let views = self.views();
        let split = views.len() > 1;
        for view in views {
            view.update(cx, |view, _| view.set_in_split(split));
        }
    }

    /// Closes a pane (⌘W), asking first if a command runs in it.
    pub fn close_pane(
        &mut self,
        view: &Entity<TerminalView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(name) = view.read(cx).running_process() else {
            return self.remove_pane(view, window, cx);
        };
        let answer = confirm_terminate(&[name], window, cx);
        let view = view.clone();
        cx.spawn_in(window, async move |this, cx| {
            if answer.await {
                this.update_in(cx, |this, window, cx| this.remove_pane(&view, window, cx))
                    .ok();
            }
        })
        .detach();
    }

    /// Closes a pane without asking: the plugin that opened it closes it (part 8.2). The last pane
    /// gone empties the tab.
    pub fn close_view(
        &mut self,
        view: &Entity<TerminalView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.remove_pane(view, window, cx);
    }

    /// Removes a pane without asking (its shell exited, or closing was confirmed); its terminal is
    /// dropped with it, which hangs up its shell. Focus moves to the neighbor that comes next in
    /// order (the previous one for the last pane) if the pane had it; the last pane gone empties
    /// the tab.
    fn remove_pane(
        &mut self,
        view: &Entity<TerminalView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let views = self.views();
        let Some(index) = views.iter().position(|pane| pane == view) else {
            return;
        };
        let had_focus = view.focus_handle(cx).contains_focused(window, cx);
        self.panes = self.panes.take().and_then(|panes| panes.without(view));
        self.subscriptions.retain(|(id, _)| *id != view.entity_id());
        let remaining = self.views();
        self.mark_split(cx);
        let Some(neighbor) = remaining.get(index.min(remaining.len().saturating_sub(1))) else {
            return cx.emit(TerminalGroupEvent::Empty);
        };
        if self.active == *view {
            self.active = neighbor.clone();
        }
        if had_focus {
            window.focus(&self.active.focus_handle(cx));
        }
        cx.emit(TerminalGroupEvent::TitleChanged);
        cx.notify();
    }

    /// ⌥⇥ / ⌥⇧⇥: focus to the next or the previous pane, around the end.
    fn focus_neighbor(&mut self, step: isize, window: &mut Window, cx: &mut Context<Self>) {
        let views = self.views();
        let Some(index) = views.iter().position(|view| *view == self.active) else {
            return;
        };
        let next = (index as isize + step).rem_euclid(views.len() as isize) as usize;
        window.focus(&views[next].focus_handle(cx));
    }

    /// A divider of the split at `path` is being dragged: its two neighbors share their length
    /// anew, neither shorter than [`MIN_PANE`].
    fn drag_divider(
        &mut self,
        path: &[usize],
        event: &DragMoveEvent<DraggedDivider>,
        cx: &mut Context<Self>,
    ) {
        let drag = event.drag(cx);
        if drag.group != cx.entity_id() || drag.path != path {
            return;
        }
        let index = drag.index;
        let Some(split) = self
            .panes
            .as_mut()
            .and_then(|panes| panes.split_at_mut(path))
        else {
            return;
        };
        let (position, start, length) = match split.axis {
            Axis::Horizontal => (
                event.event.position.x,
                event.bounds.left(),
                event.bounds.size.width,
            ),
            Axis::Vertical => (
                event.event.position.y,
                event.bounds.top(),
                event.bounds.size.height,
            ),
        };
        let length = f32::from(length);
        if length <= 0. || index + 1 >= split.ratios.len() {
            return;
        }
        let at = f32::from(position - start) / length;
        let before: f32 = split.ratios[..index].iter().sum();
        let pair = split.ratios[index] + split.ratios[index + 1];
        let min = (MIN_PANE / length).min(pair / 2.);
        let first = (at - before).clamp(min, pair - min);
        split.ratios[index] = first;
        split.ratios[index + 1] = pair - first;
        self.resizing = true;
        cx.notify();
    }

    /// A terminal of the tab. Of several, all but the active one are dimmed — also while the keyboard is elsewhere:
    /// the bright one is where it comes back to.
    fn render_view(
        &self,
        view: &Entity<TerminalView>,
        several: bool,
        window: &Window,
    ) -> AnyElement {
        let bright = !several || *view == self.active;
        let pane = div().size_full().child(view.clone()).with_transition(
            ("terminal-pane-dim", view.entity_id()),
            if bright { 1. } else { DIMMED },
            motion::FADE,
            |pane, opacity| pane.opacity(opacity),
        );
        // A pane a split just added slides in from the side it was added on, within its
        // cell; the space was shared anew at once (the terminals reflow once).
        match self.appeared {
            Some((id, axis, since)) if id == view.entity_id() => {
                let (dx, dy) = match axis {
                    Axis::Horizontal => (motion::SLIDE, 0.),
                    Axis::Vertical => (0., motion::SLIDE),
                };
                let value = motion::animate(since, PANE_APPEAR, window);
                motion::Appear::slide(dx, dy)
                    .style(div().size_full().child(pane), value)
                    .into_any_element()
            }
            _ => pane.into_any_element(),
        }
    }

    fn render_pane(
        &self,
        pane: &Pane<Entity<TerminalView>>,
        path: &[usize],
        several: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match pane {
            Pane::Leaf(view) => self.render_view(view, several, window),
            Pane::Split(split) => {
                let horizontal = split.axis == Axis::Horizontal;
                let children: Vec<AnyElement> = split
                    .children
                    .iter()
                    .zip(&split.ratios)
                    .enumerate()
                    .map(|(index, (child, ratio))| {
                        let mut child_path = path.to_vec();
                        child_path.push(index);
                        let element = self.render_pane(child, &child_path, several, window, cx);
                        div()
                            .flex_none()
                            .relative()
                            .overflow_hidden()
                            .when(horizontal, |cell| cell.h_full().w(relative(*ratio)))
                            .when(!horizontal, |cell| cell.w_full().h(relative(*ratio)))
                            .child(element)
                            .into_any_element()
                    })
                    .collect();
                let mut boundary = 0.;
                let dividers: Vec<AnyElement> = split.ratios[..split.ratios.len() - 1]
                    .iter()
                    .enumerate()
                    .map(|(index, ratio)| {
                        boundary += ratio;
                        self.render_divider(split.axis, path, index, boundary, cx)
                    })
                    .collect();
                let split_path = path.to_vec();
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .when(horizontal, |split| split.flex_row())
                    .when(!horizontal, |split| split.flex_col())
                    .on_drag_move(cx.listener(
                        move |this, event: &DragMoveEvent<DraggedDivider>, _, cx| {
                            this.drag_divider(&split_path, event, cx)
                        },
                    ))
                    .children(children)
                    .children(dividers)
                    .into_any_element()
            }
        }
    }

    /// The divider at `boundary` (a share of the split's length): a thin line in the middle of a
    /// wider grab area, lit on hover and while dragged.
    fn render_divider(
        &self,
        axis: Axis,
        path: &[usize],
        index: usize,
        boundary: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let horizontal = axis == Axis::Horizontal;
        let dragged = DraggedDivider {
            group: cx.entity_id(),
            path: path.to_vec(),
            index,
        };
        let id = ElementId::Name(format!("terminal-divider-{path:?}-{index}").into());
        let lit = self.resizing && cx.has_active_drag();
        // With an id, its hover fades in and out (scoped by the divider's id).
        let line = div()
            .id("line")
            .flex_none()
            .when(horizontal, |line| line.w(px(1.)).h_full())
            .when(!horizontal, |line| line.h(px(1.)).w_full())
            .bg(if lit { ui.accent } else { ui.divider })
            .when(!lit, |line| {
                line.group_hover(DIVIDER_GROUP, move |style| style.bg(ui.accent))
            });
        div()
            .id(id)
            .group(DIVIDER_GROUP)
            .absolute()
            .flex()
            .items_center()
            .justify_center()
            .when(horizontal, |divider| {
                divider
                    .top_0()
                    .bottom_0()
                    .left(relative(boundary))
                    .ml(px(-DIVIDER_HIT / 2.))
                    .w(px(DIVIDER_HIT))
                    .cursor(CursorStyle::ResizeLeftRight)
            })
            .when(!horizontal, |divider| {
                divider
                    .left_0()
                    .right_0()
                    .top(relative(boundary))
                    .mt(px(-DIVIDER_HIT / 2.))
                    .h(px(DIVIDER_HIT))
                    .cursor(CursorStyle::ResizeUpDown)
            })
            .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
            .child(line)
            .into_any_element()
    }
}

impl TerminalGroup {
    /// The card of a split whose shell didn't start, in the half the pane would have.
    fn render_failure(&self, cx: &mut Context<Self>) -> Option<Div> {
        let (failure, axis) = self.failure.as_ref()?;
        let (ui, axis) = (Theme::ui(cx), *axis);
        let card = failure_card(
            failure,
            ui,
            cx.listener(move |this, _: &ClickEvent, window, cx| this.split(axis, window, cx)),
            Some(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.failure = None;
                window.focus(&this.active.focus_handle(cx));
                cx.notify();
            })),
        );
        let half = div().flex_1().min_w_0().min_h_0().border_color(ui.divider);
        Some(
            match axis {
                Axis::Horizontal => half.border_l_1(),
                Axis::Vertical => half.border_t_1(),
            }
            .child(card),
        )
    }
}

impl Focusable for TerminalGroup {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.active_view().focus_handle(cx)
    }
}

impl Render for TerminalGroup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.resizing &= cx.has_active_drag();
        if self
            .appeared
            .is_some_and(|(_, _, since)| !motion::running(since, PANE_APPEAR))
        {
            self.appeared = None;
        }
        let several = self.views().len() > 1;
        let panes = self
            .panes
            .as_ref()
            .map(|panes| self.render_pane(panes, &[], several, window, cx));
        let failed = self.render_failure(cx);
        let below = matches!(self.failure, Some((_, Axis::Vertical)));
        div()
            .size_full()
            .flex()
            .when(below, |tab| tab.flex_col())
            .on_action(cx.listener(|this, _: &ClosePane, window, cx| {
                let view = this.active_view();
                this.close_pane(&view, window, cx)
            }))
            .on_action(cx.listener(|this, _: &SplitRight, window, cx| {
                this.split(Axis::Horizontal, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &SplitDown, window, cx| {
                    this.split(Axis::Vertical, window, cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &FocusNextPane, window, cx| {
                    this.focus_neighbor(1, window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &FocusPreviousPane, window, cx| {
                this.focus_neighbor(-1, window, cx)
            }))
            .child(div().flex_1().min_w_0().min_h_0().children(panes))
            .children(failed)
    }
}
