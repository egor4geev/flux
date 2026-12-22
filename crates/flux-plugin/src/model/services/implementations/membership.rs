use crate::api::events::Event;
use crate::model::services::{Membership, members};
use crate::runtime::InstanceRole;

impl Membership {
    /// The instance's `activate` returned: the service's start is told to every window's
    /// instance (`service-started`).
    pub(crate) fn started(&self) {
        if self.role != InstanceRole::Service {
            return;
        }
        let all = members().lock().unwrap();
        let Some(members) = all.get(&self.plugin) else {
            return;
        };
        if members
            .service
            .as_ref()
            .is_some_and(|service| service.token == self.token)
        {
            for window in members.windows.values() {
                window.events.send(Event::ServiceStarted);
            }
        }
    }

    /// A window's instance started again in a new sandbox (a new project root): for the service
    /// it is a new instance — `window-closed`, then `window-opened`.
    pub(crate) fn restarted(&self) {
        let InstanceRole::Window(window) = self.role else {
            return;
        };
        let all = members().lock().unwrap();
        if let Some(service) = all.get(&self.plugin).and_then(|m| m.service.as_ref()) {
            service.events.send(Event::WindowClosed(window));
            service.events.send(Event::WindowOpened(window));
        }
    }
}

impl Drop for Membership {
    fn drop(&mut self) {
        let mut all = members().lock().unwrap();
        let Some(members) = all.get_mut(&self.plugin) else {
            return;
        };
        match self.role {
            InstanceRole::Service => {
                if members
                    .service
                    .as_ref()
                    .is_some_and(|service| service.token == self.token)
                {
                    members.service = None;
                }
            }
            InstanceRole::Window(window) => {
                if members
                    .windows
                    .get(&window)
                    .is_some_and(|member| member.token == self.token)
                {
                    members.windows.remove(&window);
                    if let Some(service) = &members.service {
                        service.events.send(Event::WindowClosed(window));
                    }
                }
            }
        }
        if members.service.is_none() && members.windows.is_empty() {
            all.remove(&self.plugin);
        }
    }
}
