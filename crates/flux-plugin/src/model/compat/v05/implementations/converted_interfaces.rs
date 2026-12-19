//! The interfaces whose types changed since 0.5: Claude, converted to the current ones.

use crate::api::bindings::flux::plugin as current;
use crate::model::compat::v05::bindings::flux::plugin as v5;
use crate::runtime::State;

// --- `claude`: a new session without its id ---

impl v5::claude::Host for State {
    fn new_session(&mut self, spec: v5::claude::SessionSpec) -> Result<(), String> {
        current::agent::Host::new_session(self, from_v5_session(spec)).map(drop)
    }
}

fn from_v5_session(spec: v5::claude::SessionSpec) -> current::agent::SessionSpec {
    current::agent::SessionSpec {
        agent: None,
        title: spec.title,
        attachments: spec
            .attachments
            .into_iter()
            .map(|attachment| current::agent::Attachment {
                label: attachment.label,
                markdown: attachment.markdown,
            })
            .collect(),
        prompt: spec.prompt,
        send: spec.send,
        plan_mode: spec.plan_mode,
    }
}
