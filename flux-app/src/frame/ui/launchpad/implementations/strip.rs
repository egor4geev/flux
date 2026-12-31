use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, DragMoveEvent, ScrollHandle, Stateful, actions, div, px};

use crate::base::components as ui;
use crate::base::settings::{self, Density, ToolZone, UiStyle};
use crate::base::theme::Theme;
use crate::frame::ui::launchpad::{
    DraggedTool, DropPlace, StripShape, StripTool, StripViews, Tool, available, before, drop_place,
    has_buttons, more_button, strip_height, tool_button, tools, zones,
};
use crate::workspace::Workspace;

actions!(
    launchpad,
    [
        /// The Claude icon: shows the console, or hides it when shown, whatever has the focus
        /// (⌘Esc, `claude::ToggleClaude`, goes by the focus). Not in the command palette.
        ToggleClaude,
        ToggleBoards,
        /// The Commit icon toggles the visible panel regardless of focus.
        ToggleCommit,
        /// The Terminal icon toggles the visible panel regardless of focus.
        ToggleTerminal,
        /// The Problems icon and the counts of the status bar toggle the visible panel regardless
        /// of focus. Not in the command palette.
        ToggleProblems,
        /// The window on the left goes, or the one last shown there comes back.
        ToggleSidebar,
        /// Every tool where it stands by default.
        RestorePanelLayout,
    ]
);

/// The space before a strip's first button and after its last one.
const INSET: f32 = 7.;

/// How much of the gap between the islands a strip gives back: its buttons have room of their own.
const TIGHTER: f32 = 0.65;

/// The tool strips at the left and the right of the islands.
pub fn render(workspace: &mut Workspace, cx: &mut Context<Workspace>) -> StripViews {
    if !cx.has_active_drag() {
        workspace.strips.dragged = None;
        workspace.strips.drop = None;
    }
    let tools = tools(workspace, &cx.entity(), cx);
    let panels = settings::panels(cx);
    let layout = panels.tools;
    let known = available(&tools);
    let (left, right) = (
        panels.strips && has_buttons(&layout, &known, false),
        panels.strips && has_buttons(&layout, &known, true),
    );
    let side = |is_right: bool, more: bool| {
        let (top, bottom) = zones(is_right);
        let of = |zone| {
            layout
                .arrange(zone, &known)
                .iter()
                .filter_map(|id| tools.iter().find(|tool| tool.id == id.as_str()).cloned())
                .collect::<Vec<_>>()
        };
        // A plugin's window of the "…" menu has its button while it is open.
        let mut visiting = of(ToolZone::Hidden);
        visiting.retain(|tool| more && tool.open && Tool::from_id(&tool.id).is_none());
        let (top, bottom) = (of(top), of(bottom));
        strip(workspace, is_right, [top, visiting, bottom], more, cx)
    };
    let dragging = workspace.strips.dragged.is_some();
    StripViews {
        left: left.then(|| side(false, true)),
        right: right.then(|| side(true, !left)),
        vacant: [(false, left), (true, right)]
            .into_iter()
            .filter(|(_, shown)| dragging && !shown)
            .map(|(is_right, _)| vacant(workspace, is_right, cx))
            .collect(),
    }
}

/// Whether the strips are off or have no button at all: the "…" is in the title bar then.
pub fn all_hidden(workspace: &Workspace, cx: &Context<Workspace>) -> bool {
    let panels = settings::panels(cx);
    if !panels.strips {
        return true;
    }
    let known = available(&tools(workspace, &cx.entity(), cx));
    [false, true]
        .into_iter()
        .all(|right| !has_buttons(&panels.tools, &known, right))
}

/// From one button to the next.
fn button_gap(cx: &Context<Workspace>) -> f32 {
    match settings::density(cx) {
        Density::Spacious => 6.,
        Density::Compact => 3.,
    }
}

fn strip(
    workspace: &Workspace,
    right: bool,
    [top, visiting, bottom]: [Vec<StripTool>; 3],
    more: bool,
    cx: &Context<Workspace>,
) -> AnyElement {
    let ui = Theme::ui(cx);
    let metrics = ui::metrics(cx);
    let flat = ui::style(cx) == UiStyle::Flat;
    let gap = button_gap(cx);
    let pitch = metrics.strip_button + gap;
    let buttons = top.len() + visiting.len() + usize::from(more) + bottom.len();
    let scroll = workspace.strips.scrolls[usize::from(right)].clone();
    let room = scroll.bounds().size.height.into();
    let shape = StripShape {
        height: strip_height(room, buttons, INSET, pitch),
        inset: INSET,
        pitch,
        top: top.len(),
        bottom: bottom.len(),
    };
    let tighter = px(-TIGHTER * metrics.gap);
    let marker = workspace
        .strips
        .drop
        .and_then(|place| marker(place, shape, metrics.strip_button, gap, right, ui.accent));
    let column = div()
        .id(if right { "strip-right" } else { "strip-left" })
        .relative()
        .flex_none()
        .w(px(metrics.strip))
        .h_full()
        // A low window (a large scale) doesn't hold all the buttons.
        .overflow_y_scroll()
        .track_scroll(&scroll)
        .py(px(INSET))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(gap))
        // Flat (part 10.4): a line divides the strip from the panels.
        .when(flat, |strip| {
            let strip = strip.border_color(ui.island_border);
            if right {
                strip.border_l_1()
            } else {
                strip.border_r_1()
            }
        })
        .when(!flat && right, |strip| strip.ml(tighter))
        .when(!flat && !right, |strip| strip.mr(tighter))
        .children(top.into_iter().map(|tool| tool_button(tool, cx)))
        .children(visiting.into_iter().map(|tool| tool_button(tool, cx)))
        .when(more, |strip| strip.child(more_button(cx)))
        .child(div().flex_1())
        .children(bottom.into_iter().map(|tool| tool_button(tool, cx)))
        .children(marker);
    receiving(column, shape, scroll, right, cx).into_any_element()
}

/// The place a side without buttons offers while one is dragged: over the islands, so that nothing
/// moves under the pointer.
fn vacant(workspace: &Workspace, right: bool, cx: &Context<Workspace>) -> AnyElement {
    let ui = Theme::ui(cx);
    let (top, bottom) = zones(right);
    let over = workspace
        .strips
        .drop
        .is_some_and(|place| [top, bottom].contains(&place.zone));
    let shape = StripShape {
        height: 0.,
        inset: INSET,
        pitch: 1.,
        top: 0,
        bottom: 0,
    };
    let place = div()
        .id(if right {
            "strip-vacant-right"
        } else {
            "strip-vacant-left"
        })
        .absolute()
        .top_0()
        .bottom_0()
        .when(right, |place| place.right_0())
        .when(!right, |place| place.left_0())
        .w(px(ui::metrics(cx).strip))
        .rounded(px(ui::RADIUS_SM))
        .border_1()
        .border_dashed()
        .border_color(ui.accent)
        .bg(ui.accent_soft)
        .when(!over, |place| place.opacity(0.55));
    receiving(place, shape, ScrollHandle::default(), right, cx).into_any_element()
}

/// A strip that takes a dragged button, `scroll`ed or not.
fn receiving(
    strip: Stateful<Div>,
    shape: StripShape,
    scroll: ScrollHandle,
    right: bool,
    cx: &Context<Workspace>,
) -> Stateful<Div> {
    strip
        .on_drag_move(cx.listener(
            move |workspace, event: &DragMoveEvent<DraggedTool>, _, cx| {
                let (top, bottom) = zones(right);
                let place = event.bounds.contains(&event.event.position).then(|| {
                    let shape = StripShape {
                        height: shape.height.max(event.bounds.size.height.into()),
                        ..shape
                    };
                    let top = event.bounds.top() + scroll.offset().y;
                    drop_place((event.event.position.y - top).into(), shape, right)
                });
                // Off this strip: its own marker goes, the other side's stays.
                let ours = workspace
                    .strips
                    .drop
                    .is_some_and(|shown| [top, bottom].contains(&shown.zone));
                if place != workspace.strips.drop && (place.is_some() || ours) {
                    workspace.strips.drop = place;
                    cx.notify();
                }
            },
        ))
        .on_drop(cx.listener(|workspace, dragged: &DraggedTool, _, cx| {
            workspace.strips.dragged = None;
            let Some(place) = workspace.strips.drop.take() else {
                return cx.notify();
            };
            let known = available(&tools(workspace, &cx.entity(), cx));
            settings::update_panels(cx, |panels| {
                let shown = panels.tools.arrange(place.zone, &known);
                let next = before(&shown, place.index, &dragged.id);
                panels.tools.place(&dragged.id, place.zone, next, &known);
            });
            cx.notify();
        }))
}

/// The line where a dragged button would land, in the space between two.
fn marker(
    place: DropPlace,
    shape: StripShape,
    button: f32,
    gap: f32,
    right: bool,
    color: gpui::Hsla,
) -> Option<Div> {
    let (top, bottom) = zones(right);
    let line = div()
        .absolute()
        .left_0()
        .right_0()
        .flex()
        .justify_center()
        .child(div().w(px(button)).h(px(2.)).rounded(px(1.)).bg(color));
    if place.zone == top {
        let y = shape.inset + place.index as f32 * shape.pitch - gap / 2. - 1.;
        Some(line.top(px(y)))
    } else if place.zone == bottom {
        let after = shape.bottom - place.index.min(shape.bottom);
        let y = shape.height - shape.inset - after as f32 * shape.pitch + gap / 2. - 1.;
        Some(line.top(px(y)))
    } else {
        None
    }
}
