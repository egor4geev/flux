//! The mouse over the output with ⌘ held: the link under it is looked up, underlined, and
//! opened on a click.

use flux_term::GridPoint;
use gpui::{
    Context, ModifiersChangedEvent, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point,
    Window, px,
};

use crate::terminal::api::TerminalViewEvent;
use crate::terminal::ui::element::TerminalLayout;
use crate::terminal::ui::links::{HoveredLink, resolve};
use crate::terminal::ui::view::TerminalView;

/// The mouse moved over the terminal text. While a button is held the mouse selects text, so only
/// ⌘ alone points at links.
pub fn mouse_moved(
    view: &mut TerminalView,
    event: &MouseMoveEvent,
    _: &mut Window,
    cx: &mut Context<TerminalView>,
) {
    let pointing = event.modifiers.secondary() && event.pressed_button.is_none();
    hover(view, pointing.then_some(event.position), cx);
}

/// ⌘ pressed or released (the event comes to the focused terminal): the link under the mouse
/// appears or goes away.
pub fn modifiers_changed(
    view: &mut TerminalView,
    event: &ModifiersChangedEvent,
    window: &mut Window,
    cx: &mut Context<TerminalView>,
) {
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
    let Some(found) = point_at(view, event.position).and_then(|point| find(view, point)) else {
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
