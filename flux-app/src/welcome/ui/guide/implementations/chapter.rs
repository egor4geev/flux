use crate::i18n::tr;
use crate::welcome::ui::guide::{Chapter, SLIDES, Slide};

impl Chapter {
    pub const ALL: [Chapter; 3] = [Chapter::Setup, Chapter::Tour, Chapter::Start];

    pub fn title(self) -> &'static str {
        match self {
            Chapter::Setup => tr("Setup"),
            Chapter::Tour => tr("Tour"),
            Chapter::Start => tr("Start"),
        }
    }

    /// The chapter's first slide: where its name in the bar and Skip lead.
    pub fn first_slide(self) -> Slide {
        SLIDES
            .into_iter()
            .find(|slide| slide.chapter() == self)
            .expect("every chapter has slides")
    }

    /// The chapter after this one.
    pub fn next(self) -> Option<Chapter> {
        match self {
            Chapter::Setup => Some(Chapter::Tour),
            Chapter::Tour => Some(Chapter::Start),
            Chapter::Start => None,
        }
    }
}
