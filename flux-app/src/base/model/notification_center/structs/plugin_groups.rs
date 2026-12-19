use crate::base::api::GroupInfo;

/// The groups plugins registered.
#[derive(Default)]
pub(in crate::base::model::notification_center) struct PluginGroups(
    pub(in crate::base::model::notification_center) Vec<GroupInfo>,
);
