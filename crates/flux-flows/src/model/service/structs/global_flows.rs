use gpui::Entity;

use crate::model::service::FlowsModel;

pub(in crate::model::service) struct GlobalFlows(pub(in crate::model::service) Entity<FlowsModel>);
