use std::path::PathBuf;

use crate::plugins::model::emoji::library::{Emoji, Tone};

/// The emoji chosen lately (the latest first, each in no tone: they show in the current one) and
/// the skin tone chosen — shared by every panel, kept in their file.
#[derive(Default)]
pub struct Recent {
    pub emoji: Vec<&'static Emoji>,
    pub tone: Tone,
    pub(in crate::plugins::model::emoji) path: Option<PathBuf>,
}
