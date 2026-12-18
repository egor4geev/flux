use crate::base::model::settings::{OpenProjectIn, ProjectSettings};

impl Default for ProjectSettings {
    fn default() -> Self {
        Self {
            open_in: OpenProjectIn::default(),
            reopen: true,
        }
    }
}
