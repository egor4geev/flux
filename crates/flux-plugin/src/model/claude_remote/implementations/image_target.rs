use crate::model::claude_remote::{ImageTarget, RemoteEvent, RemoteImage, watchers};

impl ImageTarget {
    /// Do not broadcast an explicitly shared photo to the other subscribers of agent events.
    pub fn for_plugin(plugin: &str) -> Option<Self> {
        let subscribers = watchers().lock().unwrap();
        let mut matching = subscribers.iter().filter(|w| w.plugin.as_ref() == plugin);
        let token = matching.next()?.token;
        matching.next().is_none().then_some(Self { token })
    }

    /// One use. Restarting the plugin invalidates the old confirmation. Success only means
    /// its own event queue accepted the photo, not that a remote service delivered it.
    pub fn enqueue(self, session: String, image: RemoteImage) -> bool {
        let Some(event) = crate::host::claude_remote::event(RemoteEvent::Images {
            session,
            images: vec![image],
        }) else {
            return false;
        };
        watchers()
            .lock()
            .unwrap()
            .iter()
            .find(|w| w.token == self.token)
            .is_some_and(|w| w.events.send(event))
    }
}
