use crate::welcome::ui::guide::{Chapter, Slide, Tour};

/// The guide's slides, in order.
pub const SLIDES: [Slide; 11] = [
    Slide::Welcome,
    Slide::Appearance,
    Slide::Languages,
    Slide::Claude,
    Slide::Tour(Tour::Search),
    Slide::Tour(Tour::Code),
    Slide::Tour(Tour::Git),
    Slide::Tour(Tour::Claude),
    Slide::Tour(Tour::Windows),
    Slide::Shortcuts,
    Slide::Finish,
];

impl Slide {
    pub fn chapter(self) -> Chapter {
        match self {
            Slide::Welcome | Slide::Appearance | Slide::Languages | Slide::Claude => Chapter::Setup,
            Slide::Tour(_) | Slide::Shortcuts => Chapter::Tour,
            Slide::Finish => Chapter::Start,
        }
    }

    /// The slide's place in [`SLIDES`].
    pub fn index(self) -> usize {
        SLIDES
            .iter()
            .position(|slide| *slide == self)
            .expect("every slide is in SLIDES")
    }

    /// Its name for scenarios (`FLUX_SCENARIO_WELCOME=tour-git`).
    pub fn id(self) -> &'static str {
        match self {
            Slide::Welcome => "welcome",
            Slide::Appearance => "appearance",
            Slide::Languages => "languages",
            Slide::Claude => "claude",
            Slide::Tour(Tour::Search) => "tour-search",
            Slide::Tour(Tour::Code) => "tour-code",
            Slide::Tour(Tour::Git) => "tour-git",
            Slide::Tour(Tour::Claude) => "tour-claude",
            Slide::Tour(Tour::Windows) => "tour-windows",
            Slide::Shortcuts => "shortcuts",
            Slide::Finish => "finish",
        }
    }

    #[cfg(feature = "scenario")]
    pub fn from_id(id: &str) -> Option<Slide> {
        if id == "agents" {
            return Some(Slide::Claude);
        }
        SLIDES.into_iter().find(|slide| slide.id() == id)
    }
}
