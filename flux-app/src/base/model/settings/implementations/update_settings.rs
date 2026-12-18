use crate::base::model::settings::UpdateSettings;

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            check_automatically: true,
            channel: flux_update::Channel::of(&flux_update::current_version()),
        }
    }
}
