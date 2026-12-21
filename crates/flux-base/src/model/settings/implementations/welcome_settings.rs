use crate::model::settings::WelcomeSettings;

impl Default for WelcomeSettings {
    fn default() -> Self {
        Self { whats_new: true }
    }
}
