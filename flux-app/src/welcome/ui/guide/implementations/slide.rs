use crate::i18n::tr;
use crate::welcome::ui::guide::{Chapter, Slide, Tour};

/// The guide's slides, in order.
pub const SLIDES: [Slide; 12] = [
    Slide::Welcome,
    Slide::Appearance,
    Slide::Opening,
    Slide::Languages,
    Slide::Agents,
    Slide::Tour(Tour::Search),
    Slide::Tour(Tour::Code),
    Slide::Tour(Tour::Git),
    Slide::Tour(Tour::Agents),
    Slide::Tour(Tour::Windows),
    Slide::Shortcuts,
    Slide::Finish,
];

impl Slide {
    pub fn chapter(self) -> Chapter {
        match self {
            Slide::Welcome
            | Slide::Appearance
            | Slide::Opening
            | Slide::Languages
            | Slide::Agents => Chapter::Setup,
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

    /// Its name for whoever points at its dot.
    pub fn title(self) -> &'static str {
        match self {
            Slide::Welcome => tr("Greeting"),
            Slide::Appearance => tr("Appearance"),
            Slide::Opening => tr("What to start with"),
            Slide::Languages => tr("Languages"),
            Slide::Agents => tr("Agents"),
            Slide::Tour(Tour::Search) => tr("Everything from the Keyboard"),
            Slide::Tour(Tour::Code) => tr("Flux Understands Your Code"),
            Slide::Tour(Tour::Git) => tr("Version Control in Windows"),
            Slide::Tour(Tour::Agents) => tr("Agents Beside Your Code"),
            Slide::Tour(Tour::Windows) => tr("Tool Windows"),
            Slide::Shortcuts => tr("Keyboard Shortcuts"),
            Slide::Finish => tr("All Set"),
        }
    }

    /// The landscape stands tall over the steps without much to choose, and is a strip over the rest.
    pub fn spacious(self) -> bool {
        matches!(self, Slide::Welcome | Slide::Finish)
    }

    /// Its name for scenarios (`FLUX_SCENARIO_WELCOME=tour-git`).
    pub fn id(self) -> &'static str {
        match self {
            Slide::Welcome => "welcome",
            Slide::Appearance => "appearance",
            Slide::Opening => "start",
            Slide::Languages => "languages",
            Slide::Agents => "agents",
            Slide::Tour(Tour::Search) => "tour-search",
            Slide::Tour(Tour::Code) => "tour-code",
            Slide::Tour(Tour::Git) => "tour-git",
            Slide::Tour(Tour::Agents) => "tour-agents",
            Slide::Tour(Tour::Windows) => "tour-windows",
            Slide::Shortcuts => "shortcuts",
            Slide::Finish => "finish",
        }
    }

    #[cfg(feature = "scenario")]
    pub fn from_id(id: &str) -> Option<Slide> {
        SLIDES.into_iter().find(|slide| slide.id() == id)
    }
}
