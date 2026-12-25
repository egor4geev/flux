use flux_flow::{EdgeId, NodeId};
use gpui::Context;

use crate::ui::editor::{FlowsView, non_overlapping_spawn_position};
use crate::view::geometry::{
    ConnectReject, NODE_WIDTH, Pt, auto_layout_flow, connect_nodes, delete_node, disconnect_edge,
    duplicate_node, insert_node_on_edge, primary_output_port, unique_node_id,
};
use flux_base::agent_registry;
use flux_base::i18n::tr;
use flux_base::theme::Theme;

impl FlowsView {
    pub(in crate::ui) fn commit_node_move(
        &mut self,
        node_id: NodeId,
        new_pos: Pt,
        cx: &mut Context<Self>,
    ) {
        let x = new_pos.x.round();
        let y = new_pos.y.round();
        self.mutate_current_flow(cx, |flow| {
            let Some(node) = flow.nodes.iter_mut().find(|n| n.id == node_id) else {
                return false;
            };
            if (node.position.x - x).abs() < 0.5 && (node.position.y - y).abs() < 0.5 {
                return false;
            }
            node.position.x = x;
            node.position.y = y;
            true
        });
    }

    pub(in crate::ui) fn connect_ports(
        &mut self,
        from_node: NodeId,
        from_port: String,
        to_node: NodeId,
        cx: &mut Context<Self>,
    ) {
        let mut outcome: Result<EdgeId, ConnectReject> = Err(ConnectReject::MissingNode);
        self.mutate_current_flow(cx, |flow| {
            outcome = connect_nodes(flow, &from_node, &from_port, &to_node);
            outcome.is_ok()
        });
        if let Err(reason) = outcome {
            self.show_connect_reject_notice(reason, cx);
        }
    }

    pub(in crate::ui) fn remove_edge(&mut self, edge_id: EdgeId, cx: &mut Context<Self>) {
        if self.hovered_edge.as_ref() == Some(&edge_id) {
            self.hovered_edge = None;
        }
        self.mutate_current_flow(cx, |flow| disconnect_edge(flow, &edge_id));
    }

    pub(in crate::ui) fn delete_node_by_id(&mut self, node_id: NodeId, cx: &mut Context<Self>) {
        let deleted = self.mutate_current_flow(cx, |flow| delete_node(flow, &node_id));
        if deleted && self.selected_node.as_ref() == Some(&node_id) {
            self.selected_node = None;
            self.inspector_open = false;
            self.measured_heights.borrow_mut().remove(&node_id);
            cx.notify();
        }
    }

    pub(in crate::ui) fn duplicate_node_by_id(&mut self, node_id: NodeId, cx: &mut Context<Self>) {
        let mut new_id = None;
        let ok = self.mutate_current_flow(cx, |flow| {
            new_id = duplicate_node(flow, &node_id);
            new_id.is_some()
        });
        if ok && let Some(id) = new_id {
            self.select_node(id, true, cx);
        }
    }

    pub(in crate::ui) fn auto_layout_current(&mut self, cx: &mut Context<Self>) {
        let agent_count = agent_registry::enabled_factories(cx).len().max(1);
        let measured = self.measured_heights.borrow().clone();
        let changed = self.mutate_current_flow(cx, |flow| {
            if flow.nodes.is_empty() {
                return false;
            }
            auto_layout_flow(flow, &measured, agent_count);
            true
        });
        self.fit_view(cx);
        if changed {
            self.show_notice(tr("Layout aligned"), false, cx);
        }
    }

    /// Instantiates a block from the catalog into the active flow (creating a blank flow if none
    /// exists), either inserting into `insert_edge`, dropping at `drop_world`, or auto-wiring next
    /// to the selected/last block without stacking on top of an existing sibling card.
    pub(in crate::ui) fn spawn_catalog_item(
        &mut self,
        item_id: &str,
        drop_world: Option<Pt>,
        insert_edge: Option<EdgeId>,
        cx: &mut Context<Self>,
    ) {
        let ui = Theme::ui(cx);
        let Some(item) = self.find_cached_catalog_item(item_id, ui, cx) else {
            return;
        };
        if self.current_flow(cx).is_none() {
            self.create_blank(cx);
        }
        let private = self.current_flow(cx).is_some_and(|flow| flow.private);
        let agent_ids: Vec<String> = flux_base::agent_registry::enabled_factories(cx)
            .into_iter()
            .filter(|f| !private || f.supports_private_sessions())
            .map(|f| f.descriptor().id.as_str().to_string())
            .collect();
        let selected_anchor = self.selected_node.clone();
        let was_empty = self.current_flow(cx).is_some_and(|f| f.nodes.is_empty());

        let mut spawned_id: Option<NodeId> = None;
        let inserted_into_wire = insert_edge.is_some();

        let ok = self.mutate_current_flow(cx, |flow| {
            if let Some(edge_id) = insert_edge {
                let node = item
                    .template
                    .instantiate(flow, Pt::new(0.0, 0.0), &agent_ids);
                spawned_id = insert_node_on_edge(flow, &edge_id, node);
                return spawned_id.is_some();
            }

            let anchor = selected_anchor
                .as_ref()
                .and_then(|id| flow.node(id))
                .or_else(|| flow.nodes.last())
                .cloned();
            let pos = drop_world.unwrap_or_else(|| {
                let base = match &anchor {
                    Some(a) => Pt::new(a.position.x + NODE_WIDTH + 68.0, a.position.y),
                    None => Pt::new(80.0, 120.0),
                };
                non_overlapping_spawn_position(flow, base)
            });
            let mut node = item.template.instantiate(flow, pos, &agent_ids);
            if flow.node(&node.id).is_some() {
                node.id = unique_node_id(flow, node.id.as_str());
            }
            let new_id = node.id.clone();
            flow.nodes.push(node);

            // Auto-wire when clicked (not dragged to a custom spot) and adding a non-trigger block.
            if drop_world.is_none()
                && !item.is_trigger
                && let Some(prev) = anchor
            {
                let out_port = primary_output_port(&prev);
                let _ = connect_nodes(flow, &prev.id, &out_port, &new_id);
            }
            spawned_id = Some(new_id);
            true
        });

        if ok && let Some(nid) = spawned_id {
            self.select_node(nid, true, cx);
            if was_empty || inserted_into_wire {
                self.fit_view(cx);
            }
            if inserted_into_wire {
                self.show_notice(tr("Block inserted into wire"), false, cx);
            }
        }
    }
}
