use crate::model::settings::{LandscapeScene, LandscapeSettings, LandscapeTime};

impl Default for LandscapeSettings {
    fn default() -> Self {
        Self {
            scene: LandscapeScene::default(),
            time: LandscapeTime::default(),
            motion: true,
        }
    }
}
