use gpui::Entity;

use crate::flows::model::service::FlowsModel;

pub(in crate::flows::model::service) struct GlobalFlows(
    pub(in crate::flows::model::service) Entity<FlowsModel>,
);
