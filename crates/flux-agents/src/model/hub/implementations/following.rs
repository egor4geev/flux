use flux_plugin::claude_remote::{RemoteEvent, RemoteReply};
use gpui::{Context, Entity, EntityId};

use crate::AgentStore;
use crate::model::hub::{AgentHub, FollowedStore};
use crate::services::hub::post;
use crate::session::AgentSession;

impl AgentHub {
    /// A window's store, made just now, with the `sessions` it has already: one added in the same
    /// breath as its window (a plugin's new chat in a project no window has) told of itself before
    /// the hub's subscription could hear it.
    pub(in crate::model::hub) fn follow(
        &mut self,
        store: Entity<AgentStore>,
        sessions: &[Entity<AgentSession>],
        cx: &mut Context<Self>,
    ) {
        let id = store.entity_id();
        let subscriptions = [
            cx.subscribe(&store, Self::on_store_event),
            // The window closed: its sessions end with it and leave the plugins' list.
            cx.observe_release(&store, move |hub, _, cx| hub.store_gone(id, cx)),
        ];
        self.stores.push(FollowedStore {
            store: store.downgrade(),
            _subscriptions: subscriptions,
        });
        for session in sessions {
            self.watch(session, id, cx);
        }
    }

    fn store_gone(&mut self, id: EntityId, cx: &mut Context<Self>) {
        self.stores
            .retain(|followed| followed.store.entity_id() != id);
        self.sessions.retain(|_, watched| watched.store != id);
        let gone: Vec<String> = self
            .posted
            .iter()
            .filter(|(_, (store, _))| *store == id)
            .map(|(session, _)| session.clone())
            .collect();
        for session in gone {
            self.posted.remove(&session);
            post(RemoteEvent::SessionGone(session));
        }
        for (store, _, _, reply) in self.pending_new.extract_if(.., |(store, ..)| *store == id) {
            let _ = store;
            let _ = reply.send(RemoteReply::Failed("The window closed".into()));
        }
        cx.notify();
    }
}
