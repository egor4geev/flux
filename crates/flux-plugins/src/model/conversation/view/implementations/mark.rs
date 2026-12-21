use crate::model::conversation::markup;
use crate::model::conversation::view::Mark;

impl Mark {
    pub(in crate::model::conversation::view) fn kind(self) -> markup::Kind {
        match self {
            Mark::Bold => markup::Kind::Bold,
            Mark::Italic => markup::Kind::Italic,
            Mark::Strikethrough => markup::Kind::Strikethrough,
            Mark::Spoiler => markup::Kind::Spoiler,
            Mark::Monospace => markup::Kind::Code,
        }
    }

    pub(in crate::model::conversation::view) fn marks(self) -> &'static str {
        match self {
            Mark::Bold => "**",
            Mark::Italic => "__",
            Mark::Strikethrough => "~~",
            Mark::Spoiler => "||",
            Mark::Monospace => "`",
        }
    }
}
