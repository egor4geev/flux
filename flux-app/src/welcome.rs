//! The welcome guide (part 10.7): a window of its own, slide after slide. First the setup — the
//! interface language ([`intro`]), the look ([`appearance`]), the languages one writes in
//! ([`languages`]), coding agents ([`agents`]) — then five slides about working in Flux, each with a
//! picture Flux draws itself in the chosen theme and a live task: press the keys, and the picture
//! does what Flux would ([`tour`], [`scenes`]); the keys to remember ([`shortcuts`]); and "All set"
//! with the projects to open ([`finish`]). The dots at the bottom group the slides by chapter: Setup,
//! Tour, Start. Every choice applies at once, to the guide itself as well.
//!
//! The guide opens by itself on the first launch (no `settings.json` yet): alone when Flux starts
//! from the Dock — the start screen comes when it closes — or over the project's window a moment
//! after it, when Flux starts with a project. Later: Help → Welcome Guide and the palette; Help →
//! Keyboard Shortcuts opens it on the keys. After an update to a new minor version the same window
//! shows What's New once ([`whats_new`]). It is a window like the project windows, but not one of
//! them: ⌘` doesn't go to it, it isn't reopened on startup, quitting doesn't ask about it.
//!
//! By layers: the action with a field (`actions`) and the views (`ui`): the guide and its slides.
//!
//! [`intro`]: ui::intro
//! [`appearance`]: ui::appearance
//! [`languages`]: ui::languages
//! [`agents`]: ui::agents
//! [`tour`]: ui::tour
//! [`scenes`]: ui::scenes
//! [`shortcuts`]: ui::shortcuts
//! [`finish`]: ui::finish
//! [`whats_new`]: ui::whats_new

/// The guide's action with a field: a tour slide's live task.
pub(crate) mod actions;
/// Views and elements: the guide's window and view, its slides and the tour's pictures.
mod ui {
    pub(crate) mod agents;
    pub(crate) mod appearance;
    pub(crate) mod finish;
    pub(crate) mod guide;
    pub(crate) mod intro;
    pub(crate) mod languages;
    pub(crate) mod scenes;
    pub(crate) mod scenes_vcs;
    pub(crate) mod shortcuts;
    pub(crate) mod tour;
    pub(crate) mod whats_new;
}

pub(crate) use ui::guide::{OpenGuide, ShowShortcuts, ShowWhatsNew, init, startup};
pub(crate) use ui::shortcuts::open_keys;
