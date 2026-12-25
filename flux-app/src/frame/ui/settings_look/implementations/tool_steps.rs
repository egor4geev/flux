//! Moving the tools without a pointer, and telling whether their order is the user's own.

use crate::base::settings::{ToolLayout, ToolZone};
use crate::frame::ui::launchpad::{PlacedTool, before, zones};
use crate::frame::ui::settings_look::ToolStep;

/// The tools with their default places, as [`ToolLayout`] wants them.
pub(in crate::frame::ui::settings_look) fn known(tools: &[PlacedTool]) -> Vec<(String, ToolZone)> {
    tools
        .iter()
        .map(|tool| (tool.id.to_string(), tool.zone))
        .collect()
}

/// Where the tool stands now.
pub(in crate::frame::ui::settings_look) fn zone_of(
    id: &str,
    layout: &ToolLayout,
    known: &[(String, ToolZone)],
) -> ToolZone {
    layout.placed(id).unwrap_or_else(|| {
        known
            .iter()
            .find(|(known, _)| known == id)
            .map_or(ToolZone::Hidden, |(_, zone)| *zone)
    })
}

/// Where `step` takes the tool: the zone and the tool it goes before (`None` — to the end); `None` — the
/// key has nothing to do. ↑ and ↓ go through both zones of a side, ← and → keep the height.
pub(in crate::frame::ui::settings_look) fn stepped(
    id: &str,
    step: ToolStep,
    layout: &ToolLayout,
    known: &[(String, ToolZone)],
) -> Option<(ToolZone, Option<String>)> {
    let zone = zone_of(id, layout, known);
    let shown = layout.arrange(zone, known);
    let at = shown.iter().position(|shown| shown == id)?;
    let right = matches!(zone, ToolZone::RightTop | ToolZone::RightBottom);
    let (top, bottom) = zones(right);
    let to_side = |right: bool| {
        let (top, bottom) = zones(right);
        let low = matches!(zone, ToolZone::LeftBottom | ToolZone::RightBottom);
        (if low { bottom } else { top }, None)
    };
    if zone == ToolZone::Hidden {
        return match step {
            ToolStep::Hide => None,
            ToolStep::ToRight => Some(to_side(true)),
            _ => Some(to_side(false)),
        };
    }
    match step {
        ToolStep::Up if at > 0 => Some((zone, Some(shown[at - 1].clone()))),
        ToolStep::Up if zone == bottom => Some((top, None)),
        ToolStep::Down if at + 1 < shown.len() => Some((zone, shown.get(at + 2).cloned())),
        ToolStep::Down if zone == top => {
            Some((bottom, layout.arrange(bottom, known).first().cloned()))
        }
        ToolStep::ToLeft if right => Some(to_side(false)),
        ToolStep::ToRight if !right => Some(to_side(true)),
        ToolStep::Hide => Some((ToolZone::Hidden, None)),
        _ => None,
    }
}

/// The tools of a zone in the order they stand there by default; those that came from elsewhere keep
/// their places among them.
fn in_order(zone: ToolZone, layout: &ToolLayout, known: &[(String, ToolZone)]) -> Vec<String> {
    let shown = layout.arrange(zone, known);
    let at_home = |id: &str| {
        known
            .iter()
            .any(|(known, home)| known == id && *home == zone)
    };
    let mut residents = known
        .iter()
        .filter(|(id, home)| *home == zone && shown.contains(id))
        .map(|(id, _)| id.clone());
    shown
        .iter()
        .map(|id| match at_home(id) {
            true => residents.next().unwrap_or_else(|| id.clone()),
            false => id.clone(),
        })
        .collect()
}

fn strips() -> impl Iterator<Item = ToolZone> {
    ToolZone::ALL
        .into_iter()
        .filter(|zone| *zone != ToolZone::Hidden)
}

/// The tools of a strip stand in an order of the user's own. A tool moved to another place is another
/// matter: it is a parameter by itself.
pub(in crate::frame::ui::settings_look) fn reordered(
    layout: &ToolLayout,
    known: &[(String, ToolZone)],
) -> bool {
    strips().any(|zone| in_order(zone, layout, known) != layout.arrange(zone, known))
}

/// Brings the default order back; the tools stay on their strips.
pub(in crate::frame::ui::settings_look) fn restore_order(
    layout: &mut ToolLayout,
    known: &[(String, ToolZone)],
) {
    for zone in strips() {
        for id in in_order(zone, layout, known) {
            layout.place(&id, zone, None, known);
        }
    }
}

/// The tool a dropped one goes before.
pub(in crate::frame::ui::settings_look) fn dropped_before(
    id: &str,
    zone: ToolZone,
    index: usize,
    layout: &ToolLayout,
    known: &[(String, ToolZone)],
) -> Option<String> {
    before(&layout.arrange(zone, known), index, id).map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOP: ToolZone = ToolZone::LeftTop;
    const BOTTOM: ToolZone = ToolZone::LeftBottom;

    fn tools() -> Vec<(String, ToolZone)> {
        [
            ("agents", TOP),
            ("project", TOP),
            ("search", TOP),
            ("terminal", ToolZone::Hidden),
            ("notes", BOTTOM),
        ]
        .map(|(id, zone)| (id.to_string(), zone))
        .to_vec()
    }

    /// Presses the key and tells where the tools stand then.
    fn press(layout: &mut ToolLayout, id: &str, step: ToolStep) -> String {
        let tools = tools();
        if let Some((zone, before)) = stepped(id, step, layout, &tools) {
            layout.place(id, zone, before.as_deref(), &tools);
        }
        ToolZone::ALL
            .map(|zone| layout.arrange(zone, &tools).join(" "))
            .join(" | ")
    }

    #[test]
    fn up_and_down_walk_a_side_from_end_to_end() {
        let mut layout = ToolLayout::default();
        let mut down = |id| press(&mut layout, id, ToolStep::Down);
        assert_eq!(
            down("agents"),
            "project agents search | notes |  |  | terminal"
        );
        assert_eq!(
            down("agents"),
            "project search agents | notes |  |  | terminal"
        );
        assert_eq!(
            down("agents"),
            "project search | agents notes |  |  | terminal"
        );
        assert_eq!(
            down("agents"),
            "project search | notes agents |  |  | terminal"
        );
        assert_eq!(
            down("agents"),
            "project search | notes agents |  |  | terminal"
        );
        let mut up = |id| press(&mut layout, id, ToolStep::Up);
        assert_eq!(
            up("agents"),
            "project search | agents notes |  |  | terminal"
        );
        assert_eq!(
            up("agents"),
            "project search agents | notes |  |  | terminal"
        );
        assert_eq!(
            up("project"),
            "project search agents | notes |  |  | terminal"
        );
    }

    #[test]
    fn left_and_right_change_the_side_and_keep_the_height() {
        let mut layout = ToolLayout::default();
        assert_eq!(
            press(&mut layout, "notes", ToolStep::ToRight),
            "agents project search |  |  | notes | terminal"
        );
        assert_eq!(
            press(&mut layout, "notes", ToolStep::ToRight),
            "agents project search |  |  | notes | terminal"
        );
        assert_eq!(
            press(&mut layout, "notes", ToolStep::ToLeft),
            "agents project search | notes |  |  | terminal"
        );
        // Off the strips, a key brings the tool to one of them.
        assert_eq!(
            press(&mut layout, "terminal", ToolStep::ToRight),
            "agents project search | notes | terminal |  | "
        );
        assert_eq!(
            press(&mut layout, "search", ToolStep::Hide),
            "agents project | notes | terminal |  | search"
        );
        assert_eq!(stepped("search", ToolStep::Hide, &layout, &tools()), None);
        assert_eq!(stepped("gone", ToolStep::Up, &layout, &tools()), None);
    }

    #[test]
    fn only_the_order_is_changed_and_only_it_comes_back() {
        let tools = tools();
        let mut layout = ToolLayout::default();
        assert!(!reordered(&layout, &tools));
        // Another place isn't another order.
        layout.place("terminal", TOP, Some("project"), &tools);
        layout.place("search", ToolZone::RightTop, None, &tools);
        assert!(!reordered(&layout, &tools));
        layout.place("project", TOP, Some("agents"), &tools);
        assert!(reordered(&layout, &tools));
        restore_order(&mut layout, &tools);
        assert!(!reordered(&layout, &tools));
        assert_eq!(layout.arrange(ToolZone::RightTop, &tools), ["search"]);
        let left = layout.arrange(TOP, &tools);
        assert_eq!(left, ["agents", "project", "terminal"]);
    }
}
