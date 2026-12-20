use flux_flow::{Flow, NodeId};

use crate::flows::model::geometry::{Pt, delete_node};

/// Keep existing nodes in selection order before updating the inspector.
pub(in crate::flows) fn unique_nodes(flow: Option<&Flow>, ids: Vec<NodeId>) -> Vec<NodeId> {
    let mut unique: Vec<NodeId> = Vec::with_capacity(ids.len());
    for id in ids {
        let exists = flow.is_some_and(|f| f.node(&id).is_some());
        if exists && !unique.contains(&id) {
            unique.push(id);
        }
    }
    unique
}

/// Capture the other selected nodes and their starting positions on pointer down.
pub(in crate::flows) fn drag_companions(
    flow: Option<&Flow>,
    selection: &[NodeId],
    node_id: &NodeId,
) -> Vec<(NodeId, Pt)> {
    selection
        .iter()
        .filter(|id| *id != node_id)
        .filter_map(|id| {
            let node = flow?.node(id)?;
            Some((id.clone(), Pt::new(node.position.x, node.position.y)))
        })
        .collect()
}

/// Apply rounded positions when the canvas commits a drag.
pub(in crate::flows) fn move_nodes(flow: &mut Flow, moves: &[(NodeId, Pt)]) -> bool {
    let mut changed = false;
    for (id, pos) in moves {
        if let Some(node) = flow.nodes.iter_mut().find(|n| &n.id == id) {
            let (x, y) = (pos.x.round(), pos.y.round());
            if (node.position.x - x).abs() >= 0.5 || (node.position.y - y).abs() >= 0.5 {
                node.position.x = x;
                node.position.y = y;
                changed = true;
            }
        }
    }
    changed
}

/// Delete selected blocks in one graph edit on the editor thread.
pub(in crate::flows) fn delete_nodes(flow: &mut Flow, ids: &[NodeId]) -> bool {
    let mut any = false;
    for id in ids {
        any |= delete_node(flow, id);
    }
    any
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows::templates::{TemplateKind, create_template_flow};

    #[test]
    fn selection_retains_order_and_companions_exclude_the_dragged_node() {
        let mut flow = create_template_flow(TemplateKind::TelegramResponder, &[], None, &[]);
        let a = flow.nodes[0].id.clone();
        let b = flow.nodes[1].id.clone();
        let ids = unique_nodes(
            Some(&flow),
            vec![b.clone(), NodeId::from("missing"), a.clone(), b.clone()],
        );
        assert_eq!(ids, [b.clone(), a.clone()]);
        let others = drag_companions(Some(&flow), &ids, &a);
        assert_eq!(others.len(), 1);
        assert_eq!(others[0].0, b);
        let moves = [(a, Pt::new(1.2, 4.8)), (b, Pt::new(9.0, 3.0))];
        assert!(move_nodes(&mut flow, &moves));
        assert_eq!(flow.nodes[0].position.y, 5.0);
        assert!(!move_nodes(&mut flow, &moves));
        assert!(delete_nodes(&mut flow, &ids));
        assert!(!delete_nodes(&mut flow, &ids));
    }
}
