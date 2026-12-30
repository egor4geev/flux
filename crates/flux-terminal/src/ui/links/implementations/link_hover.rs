//! The mouse over the output with ⌘ held (over a hosted output always): the link under it is looked
//! up, underlined, and opened on a click.

use flux_term::{GridPoint, MouseMode};
use gpui::{
    Context, ModifiersChangedEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, Window, px,
};

use crate::api::TerminalViewEvent;
use crate::ui::element::TerminalLayout;
use crate::ui::links::{HoveredLink, resolve};
use crate::ui::view::TerminalView;

/// Links need no ⌘: a hosted output, unless its program takes the mouse for itself.
fn opens_plainly(view: &TerminalView) -> bool {
    let takes_mouse = view
        .layout
        .is_some_and(|layout| layout.mode.mouse != MouseMode::None);
    view.is_hosted() && (view.terminal.is_display() || !takes_mouse)
}

/// The mouse moved over the terminal text. While a button is held the mouse selects text, so only
/// ⌘ alone points at links.
pub fn mouse_moved(
    view: &mut TerminalView,
    event: &MouseMoveEvent,
    _: &mut Window,
    cx: &mut Context<TerminalView>,
) {
    let asked = event.modifiers.secondary() || opens_plainly(view);
    let pointing = asked && event.pressed_button.is_none();
    hover(view, pointing.then_some(event.position), cx);
}

/// The mouse left the output: nothing is under it.
pub fn mouse_left(view: &mut TerminalView, cx: &mut Context<TerminalView>) {
    hover(view, None, cx);
}

/// ⌘ pressed or released (the event comes to the focused terminal): the link under the mouse
/// appears or goes away.
pub fn modifiers_changed(
    view: &mut TerminalView,
    event: &ModifiersChangedEvent,
    window: &mut Window,
    cx: &mut Context<TerminalView>,
) {
    if opens_plainly(view) {
        return;
    }
    let position = event.modifiers.secondary().then(|| window.mouse_position());
    hover(view, position, cx);
}

/// ⌘-click: opens the link under the mouse. `true` if there was one: the click doesn't select.
pub fn cmd_click(
    view: &mut TerminalView,
    event: &MouseDownEvent,
    _: &mut Window,
    cx: &mut Context<TerminalView>,
) -> bool {
    if !event.modifiers.secondary() || event.button != MouseButton::Left {
        return false;
    }
    open_at(view, event.position, cx)
}

/// A click that selected nothing: in a hosted output it opens the link under it.
pub fn click(view: &mut TerminalView, event: &MouseUpEvent, cx: &mut Context<TerminalView>) {
    if event.click_count == 1 && !event.modifiers.modified() && opens_plainly(view) {
        open_at(view, event.position, cx);
    }
}

/// Opens the link at `position`, as it is now. `false` if there is none.
fn open_at(
    view: &mut TerminalView,
    position: Point<Pixels>,
    cx: &mut Context<TerminalView>,
) -> bool {
    let Some(found) = point_at(view, position).and_then(|point| find(view, point)) else {
        return false;
    };
    view.links.hovered = None;
    cx.emit(TerminalViewEvent::OpenLink(found.link));
    cx.notify();
    true
}

/// Shows the link at `position` (`None` — ⌘ is up or the mouse left: none).
fn hover(view: &mut TerminalView, position: Option<Point<Pixels>>, cx: &mut Context<TerminalView>) {
    let point = position.and_then(|position| point_at(view, position));
    if point.is_some() && point == view.links.looked_at {
        return;
    }
    view.links.looked_at = point;
    let hovered = match point {
        Some(point)
            if view
                .links
                .hovered
                .as_ref()
                .is_some_and(|link| link.contains(point)) =>
        {
            return;
        }
        Some(point) => find(view, point),
        None => None,
    };
    if hovered != view.links.hovered {
        view.links.hovered = hovered;
        cx.notify();
    }
}

/// The grid cell under a window point, if the point is over the grid (not its padding or the
/// search bar).
fn point_at(view: &TerminalView, position: Point<Pixels>) -> Option<GridPoint> {
    let layout = view.layout?;
    over_grid(&layout, position).then(|| layout.grid_point(position).0)
}

fn over_grid(layout: &TerminalLayout, position: Point<Pixels>) -> bool {
    let x = position.x - layout.origin.x;
    let y = position.y - layout.origin.y;
    x >= px(0.)
        && y >= px(0.)
        && x < layout.cell_width * layout.columns as f32
        && y < layout.line_height * layout.rows as f32
}

/// The link at a cell, resolved; `None` if there is none or its path doesn't exist.
fn find(view: &TerminalView, point: GridPoint) -> Option<HoveredLink> {
    let found = view.terminal.link_at(point)?;
    let cwd = view.cwd();
    let root = view.root.as_deref();
    let link = resolve(&found.target, |path| {
        flux_term::paths::resolve(path, cwd.as_deref(), root)
    })?;
    Some(HoveredLink {
        start: found.start,
        end: found.end,
        link,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::point;

    #[test]
    fn only_points_over_the_grid_count() {
        let layout = TerminalLayout {
            origin: point(px(10.), px(20.)),
            cell_width: px(8.),
            line_height: px(18.),
            columns: 10,
            rows: 5,
            display_offset: 0,
            cursor: None,
            mode: Default::default(),
        };
        assert!(over_grid(&layout, point(px(10.), px(20.))));
        assert!(over_grid(&layout, point(px(89.5), px(109.5))));
        // Right of the last column, below the last row, in the padding before the first.
        assert!(!over_grid(&layout, point(px(90.), px(30.))));
        assert!(!over_grid(&layout, point(px(20.), px(110.))));
        assert!(!over_grid(&layout, point(px(9.), px(30.))));
    }
}
