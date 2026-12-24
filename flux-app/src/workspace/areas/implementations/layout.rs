//! The areas side by side: whether they fit, the borders between them, the way out of a side one.

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Context, CursorStyle, Div, DragMoveEvent, MouseButton, Render, Window, canvas,
    div, px, relative,
};

use crate::base::components::{self as ui, GAP, RADIUS_LG};
use crate::base::icons::IconName;
use crate::base::theme::UiColors;
use crate::i18n::tr;
use crate::project::api::AreaWidths;
use crate::terminal::actions::{FocusNextPane, FocusPreviousPane};
use crate::workspace::areas::implementations::columns::{self, AREA_MIN};
use crate::workspace::areas::{DraggedAreaEdge, TabArea};
use crate::workspace::{IslandLook, TabItem, Workspace};

/// The thickness of the handle on a border, as the tool islands' handles have it.
const RESIZE_HANDLE: f32 = GAP;

/// The gap between the areas: the islands', or the line between Flat panels.
fn gap_of(look: &IslandLook) -> f32 {
    look.gap.max(1.)
}

impl Workspace {
    /// Decides whether the side areas fit, by the room of the last frame, and returns the areas to
    /// draw: the open ones; folded, only the center, with every tab in its strip.
    pub(in crate::workspace) fn lay_out_areas(
        &mut self,
        look: &IslandLook,
        window: &Window,
        cx: &App,
    ) -> Vec<TabArea> {
        let open = self.open_areas();
        let width = match self.tab_strip.width.get() {
            // Before the first frame.
            0. => f32::from(window.viewport_size().width),
            width => width,
        };
        let folded = open.len() > 1 && !columns::fits(width, gap_of(look), open.len());
        self.areas.set_folded(folded);
        let resizing = self.tab_strip.resizing.filter(|_| cx.has_active_drag());
        self.tab_strip.resizing = resizing;
        let drawn = match folded {
            true => vec![TabArea::Center],
            false => open,
        };
        self.tab_strip.clear_but(&drawn);
        drawn
    }

    /// Measures the room of the areas; when that folds or unfolds them, the window is drawn once
    /// more.
    pub(in crate::workspace) fn measure_areas(
        &self,
        look: &IslandLook,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let known: Rc<Cell<f32>> = self.tab_strip.width.clone();
        let (gap, workspace) = (gap_of(look), cx.entity_id());
        canvas(
            move |bounds, window, _| {
                let width = f32::from(bounds.size.width);
                let before = known.replace(width);
                let fits = |width| [2, 3].map(|count| columns::fits(width, gap, count));
                if fits(before) != fits(width) {
                    window.on_next_frame(move |_, cx| cx.notify(workspace));
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
    }

    /// The row of the areas `drawn`, `islands` in their order.
    pub(in crate::workspace) fn area_row(
        &self,
        drawn: &[TabArea],
        islands: Vec<Div>,
        look: &IslandLook,
        cx: &Context<Self>,
    ) -> Div {
        let gap = gap_of(look);
        let columns = drawn
            .iter()
            .zip(islands)
            .enumerate()
            .map(|(index, (area, island))| {
                let before = index.checked_sub(1).map(|before| drawn[before]);
                self.column(*area, before, island, look, cx)
            });
        let open = drawn.to_vec();
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .gap(px(gap))
            // The lines between Flat panels.
            .when(look.flat, |row| row.bg(look.line))
            .on_drag_move(cx.listener(
                move |this, event: &DragMoveEvent<DraggedAreaEdge>, _, cx| {
                    let DraggedAreaEdge(edge) = *event.drag(cx);
                    let x = f32::from(event.event.position.x - event.bounds.left());
                    let total = f32::from(event.bounds.size.width);
                    let widths = this.areas.widths();
                    let widths = columns::dragged(total, gap, &open, widths, edge, x);
                    this.areas.set_widths(widths);
                    this.tab_strip.resizing = Some(edge);
                    cx.notify();
                },
            ))
            .children(columns)
    }

    /// An area in the row: as wide as its share, or an equal part of the rest; with the handle of
    /// the border on its left. `before` — the area there.
    fn column(
        &self,
        area: TabArea,
        before: Option<TabArea>,
        island: Div,
        look: &IslandLook,
        cx: &Context<Self>,
    ) -> Div {
        let widths = self.areas.widths();
        let share = match area {
            TabArea::Left => widths.left,
            TabArea::Center => None,
            TabArea::Right => widths.right,
        };
        let column = div()
            .relative()
            .min_w(px(AREA_MIN))
            .h_full()
            .flex()
            .flex_col();
        let column = match share {
            Some(share) => column.flex_initial().flex_basis(relative(share)),
            None => column.flex_1(),
        };
        // The border belongs to the side area next to it.
        let edge = before.map(|before| match before {
            TabArea::Left => TabArea::Left,
            _ => TabArea::Right,
        });
        column
            .child(island)
            .children(edge.map(|edge| self.border_handle(edge, look, cx)))
    }

    fn border_handle(
        &self,
        edge: TabArea,
        look: &IslandLook,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let id = match edge {
            TabArea::Left => "left-area-border",
            _ => "right-area-border",
        };
        let ui = look.ui;
        let resizing = self.tab_strip.resizing == Some(edge);
        div()
            .id(id)
            .group(id)
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(-(gap_of(look) + RESIZE_HANDLE) / 2.))
            .w(px(RESIZE_HANDLE))
            .py(px(RADIUS_LG))
            .flex()
            .justify_center()
            .cursor(CursorStyle::ResizeLeftRight)
            // The keyboard stays where it was: in the message, in the text.
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_drag(DraggedAreaEdge(edge), |dragged, _, _, cx| {
                cx.new(|_| *dragged)
            })
            // A double click makes the areas equal again.
            .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                if event.click_count() == 2 {
                    this.areas.set_widths(AreaWidths::default());
                    cx.notify();
                }
            }))
            .child(
                div()
                    .w(px(2.))
                    .h_full()
                    .rounded(px(1.))
                    .bg(ui.focus_border)
                    .when(!resizing, |line| {
                        line.opacity(0.).group_hover(id, |style| style.opacity(1.))
                    }),
            )
    }

    /// The button at the right of a side area's strip: the area closes, its tabs go to the center.
    pub(in crate::workspace) fn close_area_button(
        &self,
        area: TabArea,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let id = match area {
            TabArea::Left => "close-left-area",
            _ => "close-right-area",
        };
        ui::icon_button(id, IconName::Close, ui)
            .tooltip(ui::tooltip(
                tr("Close the area — its tabs go to the center"),
                None,
            ))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.close_area(area, window, cx)
            }))
    }

    /// Next / Previous Splitter from a terminal's last pane goes on to the next area: the keys are
    /// the same, and the terminal, which takes them first, would go around its panes for ever.
    pub(in crate::workspace) fn leave_panes(island: Div, cx: &Context<Self>) -> Div {
        island
            .capture_action(cx.listener(|this, _: &FocusNextPane, window, cx| {
                if this.at_last_pane(1, cx) && this.step_area(1, window, cx) {
                    cx.stop_propagation()
                }
            }))
            .capture_action(cx.listener(|this, _: &FocusPreviousPane, window, cx| {
                if this.at_last_pane(-1, cx) && this.step_area(-1, window, cx) {
                    cx.stop_propagation()
                }
            }))
    }

    fn at_last_pane(&self, step: isize, cx: &App) -> bool {
        let Some(TabItem::Terminal(group)) = self.active_item() else {
            return false;
        };
        let group = group.read(cx);
        let views = group.views();
        let last = match step {
            1 => views.last(),
            _ => views.first(),
        };
        last == Some(&group.active_view())
    }
}

impl Render for DraggedAreaEdge {
    /// The border itself moves; nothing hangs at the pointer.
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}
