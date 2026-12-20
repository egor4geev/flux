use flux_flow::{Flow, NodeId, ZoneTone};

use crate::flows::model::geometry::{Pt, Rect};
use crate::flows::model::zones::{next_zone_tone, unique_zone_id, zone_member_ids, zone_rect};

/// Default size of a group made on the empty canvas (world px).
const NEW_ZONE_W: f32 = 360.0;

const NEW_ZONE_H: f32 = 220.0;

/// Find groups containing a selected block before ungrouping on the canvas.
pub(in crate::flows) fn selected_zones(
    flow: &Flow,
    ids: &[NodeId],
    rects: &[(NodeId, Rect)],
) -> Vec<String> {
    flow.zones
        .iter()
        .filter(|z| {
            zone_member_ids(zone_rect(z), rects)
                .iter()
                .any(|m| ids.contains(m))
        })
        .map(|z| z.id.clone())
        .collect()
}

/// Remove the chosen frames during a canvas edit, keeping their blocks.
pub(in crate::flows) fn remove_zones(flow: &mut Flow, doomed: &[String]) -> bool {
    let before = flow.zones.len();
    flow.zones.retain(|z| !doomed.contains(&z.id));
    flow.zones.len() != before
}

/// Apply a colour chosen in the group menu during a canvas edit.
pub(in crate::flows) fn set_zone_tone(flow: &mut Flow, zone_id: &str, tone: ZoneTone) -> bool {
    match flow.zones.iter_mut().find(|z| z.id == zone_id) {
        Some(zone) if zone.tone != tone => {
            zone.tone = tone;
            true
        }
        _ => false,
    }
}

/// Create a frame at the canvas menu position and return its id for renaming.
pub(in crate::flows) fn add_empty_zone(flow: &mut Flow, title: String, at: Pt) -> String {
    let id = unique_zone_id(flow);
    let tone = next_zone_tone(flow);
    flow.zones.push(flux_flow::Zone {
        id: id.clone(),
        title: title.clone(),
        tone,
        x: at.x.round(),
        y: at.y.round(),
        width: NEW_ZONE_W,
        height: NEW_ZONE_H,
    });
    id
}

/// Apply the final frame dimensions when the canvas commits a resize.
pub(in crate::flows) fn resize_zone(flow: &mut Flow, zone_id: &str, w: f32, h: f32) -> bool {
    match flow.zones.iter_mut().find(|z| z.id == zone_id) {
        Some(zone) if zone.width != w || zone.height != h => {
            zone.width = w;
            zone.height = h;
            true
        }
        _ => false,
    }
}

/// Apply the edited title when the canvas commits a rename.
pub(in crate::flows) fn rename_zone(flow: &mut Flow, zone_id: &str, title: String) -> bool {
    match flow.zones.iter_mut().find(|z| z.id == zone_id) {
        Some(zone) if zone.title != title => {
            zone.title = title.clone();
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_report_changes_and_ungroup_only_the_selected_frame() {
        let mut flow = crate::flows::templates::create_blank_flow(&[], None);
        let id = add_empty_zone(&mut flow, "First".into(), Pt::new(0.0, 0.0));
        let other = add_empty_zone(&mut flow, "Second".into(), Pt::new(800.0, 0.0));
        assert!(resize_zone(&mut flow, &id, 400.0, 250.0));
        assert!(!resize_zone(&mut flow, &id, 400.0, 250.0));
        assert!(rename_zone(&mut flow, &id, "Group".into()));
        assert!(!rename_zone(&mut flow, &id, "Group".into()));
        assert!(set_zone_tone(&mut flow, &id, ZoneTone::Neutral));
        let node = NodeId::from("a");
        let rects = [(node.clone(), Rect::from_xywh(10.0, 20.0, 40.0, 40.0))];
        let doomed = selected_zones(&flow, &[node], &rects);
        assert_eq!(doomed, [id]);
        assert!(remove_zones(&mut flow, &doomed));
        assert_eq!(flow.zones.len(), 1);
        assert_eq!(flow.zones[0].id, other);
    }
}
