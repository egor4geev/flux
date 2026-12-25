use crate::base::icons::IconName;
use crate::project::model::new_project::{Badge, Preset};

impl Preset {
    pub(crate) fn badge(&self) -> Badge<'_> {
        self.badge
            .strip_prefix("icon:")
            .and_then(IconName::from_file_name)
            .map_or(Badge::Letters(&self.badge), Badge::Icon)
    }

    /// The commands to run after the project is there, for this system.
    pub(crate) fn steps(&self) -> &[String] {
        match cfg!(windows) && !self.steps_windows.is_empty() {
            true => &self.steps_windows,
            false => &self.steps,
        }
    }
}
