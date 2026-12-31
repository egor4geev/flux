use flux_run::{ConfigSource, RunConfig};

use crate::run::model::toolbar::MovedConfig;

impl MovedConfig {
    /// `config` is what the file says of it now; whether it is there. One whose place another has
    /// taken isn't of the file any more.
    pub(crate) fn follow(moved: &[Self], config: &mut RunConfig) -> bool {
        // One made in the window had no id, and ran nowhere.
        let same =
            |a: &RunConfig, b: &RunConfig| !a.id.is_empty() && a.id == b.id && a.name == b.name;
        if let Some(it) = moved.iter().find(|it| same(&it.was, config)) {
            *config = it.now.clone();
            return true;
        }
        if moved.iter().any(|it| same(&it.now, config)) {
            config.id = String::new();
            config.source = ConfigSource::Auto;
        }
        false
    }
}
