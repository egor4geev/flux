use crate::api::GroupInfo;

/// The groups plugins registered.
#[derive(Default)]
pub(in crate::model::notification_center) struct PluginGroups(
    pub(in crate::model::notification_center) Vec<GroupInfo>,
);
