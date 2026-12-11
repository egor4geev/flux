//! Pure geometry of canvas groups (the coloured dashed [`Zone`] frames behind blocks).
//!
//! A group stores only its frame; which blocks belong to it is derived from positions with the
//! same rule auto-layout uses (a block's centre inside the frame padded by
//! [`ZONE_MEMBER_SLOP`]), so a block dragged into a frame joins it and one dragged out leaves.

use std::collections::HashMap;

use flux_flow::{Flow, Node, NodeId, Zone, ZoneTone};

use super::geometry::{NODE_WIDTH, Pt, Rect, node_output_ports, resolved_node_height};

/// Side padding between a fitted frame and its blocks (world px).
pub(crate) const ZONE_PAD_X: f32 = 24.0;
/// Top padding: room for the title strip above the first block (world px).
pub(crate) const ZONE_PAD_TOP: f32 = 48.0;
/// Bottom padding below the lowest block (world px).
pub(crate) const ZONE_PAD_BOTTOM: f32 = 24.0;
/// The smallest frame a resize leaves (world px).
pub(crate) const ZONE_MIN_W: f32 = 200.0;
pub(crate) const ZONE_MIN_H: f32 = 120.0;
/// Height of the title strip: the handle that selects, drags and renames a group (world px).
pub(crate) const ZONE_TITLE_H: f32 = 36.0;
/// How far outside a frame a block's centre may sit and still belong to it (world px).
pub(crate) const ZONE_MEMBER_SLOP: f32 = 8.0;
/// The longest group title the AI builder may set (characters).
pub(crate) const ZONE_TITLE_MAX_CHARS: usize = 40;

/// The order new groups take their colours in: the first one no other group uses.
const TONE_ORDER: [ZoneTone; 4] = [
    ZoneTone::Input,
    ZoneTone::Autonomous,
    ZoneTone::Approval,
    ZoneTone::Neutral,
];

pub(crate) fn zone_rect(zone: &Zone) -> Rect {
    Rect::from_xywh(zone.x, zone.y, zone.width, zone.height)
}

/// Whether a block with the world rect `node` belongs to the frame `zone`.
pub(crate) fn zone_contains_node(zone: Rect, node: Rect) -> bool {
    let centre = Pt::new(
        (node.min_x + node.max_x) * 0.5,
        (node.min_y + node.max_y) * 0.5,
    );
    zone.padded(ZONE_MEMBER_SLOP).contains(centre)
}

/// The blocks of `rects` (id → world rect) inside the frame `zone`, in their order.
pub(crate) fn zone_member_ids(zone: Rect, rects: &[(NodeId, Rect)]) -> Vec<NodeId> {
    rects
        .iter()
        .filter(|(_, r)| zone_contains_node(zone, *r))
        .map(|(id, _)| id.clone())
        .collect()
}

/// The frame fitted around `rects` with the group paddings; `None` for no rects.
pub(crate) fn fit_zone_around(rects: &[Rect]) -> Option<Rect> {
    let bounds = rects.iter().copied().reduce(Rect::union)?;
    Some(Rect {
        min_x: (bounds.min_x - ZONE_PAD_X).round(),
        min_y: (bounds.min_y - ZONE_PAD_TOP).round(),
        max_x: (bounds.max_x + ZONE_PAD_X).round(),
        max_y: (bounds.max_y + ZONE_PAD_BOTTOM).round(),
    })
}

/// World rects of every block from its stored position and resolved height (`measured` heights
/// when known, estimates otherwise).
pub(crate) fn node_world_rects(
    flow: &Flow,
    measured: &HashMap<NodeId, f32>,
    agent_count: usize,
) -> Vec<(NodeId, Rect)> {
    flow.nodes
        .iter()
        .map(|node: &Node| {
            let ports = node_output_ports(flow, node);
            let h = resolved_node_height(node, measured, ports.len(), agent_count, false);
            (
                node.id.clone(),
                Rect::from_xywh(node.position.x, node.position.y, NODE_WIDTH, h),
            )
        })
        .collect()
}

/// `base` if no group of `flow` is titled so, else `base 2`, `base 3`, … — the first free one.
pub(crate) fn next_zone_title(flow: &Flow, base: &str) -> String {
    let taken = |title: &str| flow.zones.iter().any(|z| z.title.trim() == title);
    if !taken(base) {
        return base.to_string();
    }
    (2..)
        .map(|n| format!("{base} {n}"))
        .find(|candidate| !taken(candidate))
        .unwrap_or_else(|| base.to_string())
}

/// The first colour of Input → Autonomous → Approval → Neutral no group of `flow` uses; Neutral
/// once all four are taken.
pub(crate) fn next_zone_tone(flow: &Flow) -> ZoneTone {
    TONE_ORDER
        .into_iter()
        .find(|tone| !flow.zones.iter().any(|z| z.tone == *tone))
        .unwrap_or(ZoneTone::Neutral)
}

/// A group id not used in `flow`: `zone-1`, `zone-2`, …
pub(crate) fn unique_zone_id(flow: &Flow) -> String {
    (1..)
        .map(|n| format!("zone-{n}"))
        .find(|id| !flow.zones.iter().any(|z| &z.id == id))
        .unwrap_or_else(|| "zone".to_string())
}

/// A frame's size after a resize, never below the minimum.
pub(crate) fn clamp_zone_size(width: f32, height: f32) -> (f32, f32) {
    (
        width.max(ZONE_MIN_W).round(),
        height.max(ZONE_MIN_H).round(),
    )
}

/// Adds a group fitted around `rects`, titled `title` with the next free colour; returns its id.
pub(crate) fn add_zone_around(flow: &mut Flow, rects: &[Rect], title: &str) -> Option<String> {
    let frame = fit_zone_around(rects)?;
    let id = unique_zone_id(flow);
    let tone = next_zone_tone(flow);
    flow.zones.push(Zone {
        id: id.clone(),
        title: title.to_string(),
        tone,
        x: frame.min_x,
        y: frame.min_y,
        width: frame.width(),
        height: frame.height(),
    });
    Some(id)
}

/// Moves the group `zone_id` by `(dx, dy)` together with the blocks `members`.
pub(crate) fn move_zone_with_members(
    flow: &mut Flow,
    zone_id: &str,
    members: &[NodeId],
    dx: f32,
    dy: f32,
) -> bool {
    let (dx, dy) = (dx.round(), dy.round());
    if dx == 0.0 && dy == 0.0 {
        return false;
    }
    let Some(zone) = flow.zones.iter_mut().find(|z| z.id == zone_id) else {
        return false;
    };
    zone.x += dx;
    zone.y += dy;
    for node in flow.nodes.iter_mut().filter(|n| members.contains(&n.id)) {
        node.position.x += dx;
        node.position.y += dy;
    }
    true
}

/// A group title from the AI builder: one line, trimmed, at most [`ZONE_TITLE_MAX_CHARS`].
pub(crate) fn clean_zone_title(raw: &str) -> String {
    let line = raw.lines().next().unwrap_or("").trim();
    match line.char_indices().nth(ZONE_TITLE_MAX_CHARS) {
        Some((cut, _)) => line[..cut].trim_end().to_string(),
        None => line.to_string(),
    }
}

/// A tone named by the AI builder; anything unknown is Neutral.
pub(crate) fn parse_zone_tone(raw: &str) -> ZoneTone {
    match raw.trim().to_ascii_lowercase().as_str() {
        "input" => ZoneTone::Input,
        "autonomous" => ZoneTone::Autonomous,
        "approval" => ZoneTone::Approval,
        _ => ZoneTone::Neutral,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashMap};

    use flux_flow::model::FLOW_SCHEMA_VERSION;
    use flux_flow::{
        Flow, FlowId, FlowScope, FluxOpConfig, LayoutPoint, Node, NodeId, NodeKind, Zone, ZoneTone,
    };

    use super::*;

    fn node(id: &str, x: f32, y: f32) -> Node {
        Node {
            id: NodeId::from(id),
            title: id.to_string(),
            description: String::new(),
            position: LayoutPoint { x, y },
            kind: NodeKind::FluxOp(FluxOpConfig::RouteProjectGroup),
        }
    }

    fn zone(id: &str, title: &str, tone: ZoneTone, x: f32, y: f32, w: f32, h: f32) -> Zone {
        Zone {
            id: id.to_string(),
            title: title.to_string(),
            tone,
            x,
            y,
            width: w,
            height: h,
        }
    }

    fn flow(nodes: Vec<Node>, zones: Vec<Zone>) -> Flow {
        Flow {
            private: false,
            private_targets: Vec::new(),
            schema_version: FLOW_SCHEMA_VERSION,
            id: FlowId::from("f"),
            name: "F".into(),
            description: String::new(),
            enabled: false,
            full_autonomy_confirmed: false,
            full_autonomy_hash: None,
            scope: FlowScope::Global,
            nodes,
            edges: Vec::new(),
            zones,
            metadata: HashMap::new(),
            extra: BTreeMap::new(),
        }
    }

    #[test]
    fn fit_pads_around_real_rects_including_the_tallest_height() {
        let a = Rect::from_xywh(100.0, 200.0, NODE_WIDTH, 140.0);
        let b = Rect::from_xywh(420.0, 180.0, NODE_WIDTH, 260.0);
        let frame = fit_zone_around(&[a, b]).unwrap();
        assert_eq!(frame.min_x, 100.0 - ZONE_PAD_X);
        assert_eq!(frame.min_y, 180.0 - ZONE_PAD_TOP);
        assert_eq!(frame.max_x, 420.0 + NODE_WIDTH + ZONE_PAD_X);
        // The taller block decides the bottom.
        assert_eq!(frame.max_y, 180.0 + 260.0 + ZONE_PAD_BOTTOM);
        assert!(fit_zone_around(&[]).is_none());
    }

    #[test]
    fn fit_uses_resolved_heights_of_the_blocks() {
        let f = flow(vec![node("a", 0.0, 0.0)], Vec::new());
        let mut measured = HashMap::new();
        measured.insert(NodeId::from("a"), 300.0);
        let rects = node_world_rects(&f, &measured, 1);
        let frame = fit_zone_around(&[rects[0].1]).unwrap();
        assert_eq!(frame.height(), ZONE_PAD_TOP + 300.0 + ZONE_PAD_BOTTOM);
    }

    #[test]
    fn membership_follows_the_block_centre() {
        let frame = Rect::from_xywh(0.0, 0.0, 400.0, 300.0);
        let inside = Rect::from_xywh(40.0, 60.0, NODE_WIDTH, 140.0);
        // Centre at x = 180 + 128 = 308 < 400, but the card sticks out on the right: still inside.
        let sticking_out = Rect::from_xywh(180.0, 60.0, NODE_WIDTH, 140.0);
        let outside = Rect::from_xywh(330.0, 60.0, NODE_WIDTH, 140.0);
        let rects = vec![
            (NodeId::from("in"), inside),
            (NodeId::from("edge"), sticking_out),
            (NodeId::from("out"), outside),
        ];
        assert_eq!(
            zone_member_ids(frame, &rects),
            vec![NodeId::from("in"), NodeId::from("edge")]
        );
    }

    #[test]
    fn moving_a_group_moves_its_members_only() {
        let mut f = flow(
            vec![node("a", 10.0, 20.0), node("b", 600.0, 20.0)],
            vec![zone("z", "G", ZoneTone::Input, 0.0, 0.0, 300.0, 200.0)],
        );
        assert!(move_zone_with_members(
            &mut f,
            "z",
            &[NodeId::from("a")],
            50.4,
            -10.0
        ));
        assert_eq!((f.zones[0].x, f.zones[0].y), (50.0, -10.0));
        assert_eq!(f.nodes[0].position.x, 60.0);
        assert_eq!(f.nodes[0].position.y, 10.0);
        assert_eq!(f.nodes[1].position.x, 600.0);
        assert!(!move_zone_with_members(&mut f, "z", &[], 0.2, 0.0));
        assert!(!move_zone_with_members(&mut f, "missing", &[], 10.0, 0.0));
    }

    #[test]
    fn resize_never_goes_below_the_minimum() {
        assert_eq!(clamp_zone_size(50.0, 40.0), (ZONE_MIN_W, ZONE_MIN_H));
        assert_eq!(clamp_zone_size(512.4, 300.6), (512.0, 301.0));
    }

    #[test]
    fn next_title_and_tone_skip_what_is_taken() {
        let mut f = flow(Vec::new(), Vec::new());
        assert_eq!(next_zone_title(&f, "Group"), "Group");
        assert_eq!(next_zone_tone(&f), ZoneTone::Input);
        f.zones
            .push(zone("z1", "Group", ZoneTone::Input, 0.0, 0.0, 1.0, 1.0));
        f.zones.push(zone(
            "z2",
            "Group 2",
            ZoneTone::Approval,
            0.0,
            0.0,
            1.0,
            1.0,
        ));
        assert_eq!(next_zone_title(&f, "Group"), "Group 3");
        assert_eq!(next_zone_tone(&f), ZoneTone::Autonomous);
        f.zones
            .push(zone("z3", "x", ZoneTone::Autonomous, 0.0, 0.0, 1.0, 1.0));
        f.zones
            .push(zone("zone-1", "y", ZoneTone::Neutral, 0.0, 0.0, 1.0, 1.0));
        assert_eq!(next_zone_tone(&f), ZoneTone::Neutral);
        assert_eq!(unique_zone_id(&f), "zone-2");
    }

    #[test]
    fn add_zone_fits_titles_and_colours_the_new_group() {
        let mut f = flow(Vec::new(), Vec::new());
        let rect = Rect::from_xywh(100.0, 100.0, NODE_WIDTH, 150.0);
        let id = add_zone_around(&mut f, &[rect], "Group").unwrap();
        let z = &f.zones[0];
        assert_eq!(z.id, id);
        assert_eq!((z.title.as_str(), z.tone), ("Group", ZoneTone::Input));
        assert_eq!((z.x, z.y), (100.0 - ZONE_PAD_X, 100.0 - ZONE_PAD_TOP));
        assert!(add_zone_around(&mut f, &[], "Group").is_none());
    }

    #[test]
    fn builder_titles_and_tones_are_cleaned() {
        assert_eq!(clean_zone_title("  Intake \nsecond line"), "Intake");
        let long = "Очень длинное название группы, которое не помещается";
        assert!(clean_zone_title(long).chars().count() <= ZONE_TITLE_MAX_CHARS);
        assert!(clean_zone_title(long).starts_with("Очень длинное"));
        assert_eq!(parse_zone_tone("Approval"), ZoneTone::Approval);
        assert_eq!(parse_zone_tone("purple"), ZoneTone::Neutral);
    }
}
