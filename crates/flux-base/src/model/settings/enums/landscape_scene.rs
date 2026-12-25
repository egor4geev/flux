/// The place the landscapes show: the start page, a new chat, an empty editor, What's New.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LandscapeScene {
    #[default]
    Alps,
    Fjords,
    Forest,
    Fuji,
    Kamchatka,
    /// No picture at all (turning off the motion leaves it, still).
    Off,
}
