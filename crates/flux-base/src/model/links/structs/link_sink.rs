use flux_plugin::api::events::Event;
use gpui::{AnyWeakEntity, App};
use std::rc::Rc;
type SendLink = dyn Fn(&str, Event, &App);

/// A window's weak event destination. The owning domain supplies the delivery method.
pub(in crate::model::links) struct LinkSink {
    pub(in crate::model::links) hub: AnyWeakEntity,
    pub(in crate::model::links) send: Rc<SendLink>,
}
