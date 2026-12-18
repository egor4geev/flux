use serde::Deserialize;

use crate::api::NotificationDisplay;

#[derive(Default, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub(in crate::model::manifest) struct RawNotifications {
    #[serde(default)]
    pub(in crate::model::manifest) display: NotificationDisplay,
}
