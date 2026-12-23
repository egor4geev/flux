use crate::model::settings::LandscapeScene;

impl LandscapeScene {
    /// The scenes in the order they are offered; "no picture" goes last.
    pub const ALL: [LandscapeScene; 6] = [
        LandscapeScene::Alps,
        LandscapeScene::Fjords,
        LandscapeScene::Forest,
        LandscapeScene::Fuji,
        LandscapeScene::Kamchatka,
        LandscapeScene::Off,
    ];

    pub fn key(self) -> &'static str {
        match self {
            LandscapeScene::Alps => "alps",
            LandscapeScene::Fjords => "fjords",
            LandscapeScene::Forest => "forest",
            LandscapeScene::Fuji => "fuji",
            LandscapeScene::Kamchatka => "kamchatka",
            LandscapeScene::Off => "none",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|scene| scene.key() == key)
    }
}
