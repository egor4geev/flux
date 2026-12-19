use crate::base::prompt_input::Look;
use crate::plugins::model::conversation::markup::Kind;

impl Kind {
    /// The look has it.
    pub fn of(self, look: Look) -> bool {
        match self {
            Kind::Bold => look.bold,
            Kind::Italic => look.italic,
            Kind::Strikethrough => look.strikethrough,
            Kind::Spoiler => look.spoiler,
            Kind::Code => look.code,
            Kind::Link => look.link,
        }
    }
}
