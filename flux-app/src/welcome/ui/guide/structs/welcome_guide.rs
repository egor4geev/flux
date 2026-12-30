use gpui::{Entity, FocusHandle, ScrollHandle, SharedString, Subscription};

use crate::base::landscape::LandscapeCards;
use crate::frame::settings_look::SchemeCards;
use crate::welcome::ui::guide::{Mode, Slide};
use crate::welcome::ui::{agents, finish, languages, tour, whats_new};

pub struct WelcomeGuide {
    /// The way forward: while it has the focus, ↵ goes on, and the main button has the ring.
    pub(in crate::welcome::ui::guide) focus_handle: FocusHandle,
    pub(crate) mode: Mode,
    pub(crate) slide: Slide,
    /// The side the slide came in from: 1 — the right (forward), -1 — the left (back).
    pub(in crate::welcome::ui::guide) direction: f32,
    /// The current slide came in from the side (`motion::Appear`); the one the window opened on
    /// is simply there.
    pub(in crate::welcome::ui::guide) moving: bool,
    /// What scrolls under the landscape: a slide, or What's New.
    pub(crate) page: ScrollHandle,
    /// The Appearance slide: the cards of the schemes and the pictures of the landscapes.
    pub(crate) schemes: Entity<SchemeCards>,
    pub(crate) landscapes: Entity<LandscapeCards>,
    /// The Languages slide: the catalog's languages, the chosen ones, their installs.
    pub(crate) languages: Entity<languages::LanguagesStep>,
    /// The Agents slide: the command line tools, the sign-in.
    pub(crate) agents: Entity<agents::AgentStep>,
    /// The tour's live tasks: the ones done.
    pub(crate) tasks: tour::Tasks,
    /// "All set": the recent projects.
    pub(crate) finish: finish::Finish,
    /// What's New: the notes of this version, and the choices made there but not saved.
    pub(crate) news: whats_new::News,
    /// The guide opened by itself on the first launch: closing it before "All set" leaves a hint.
    pub(in crate::welcome::ui::guide) first_launch: bool,
    /// Whether `onboarding_completed` or `onboarding_skipped` has already been recorded for this
    /// first-launch guide session.
    pub(in crate::welcome::ui::guide) onboarding_recorded: bool,
    /// Opened by Help → Keyboard Shortcuts: the keys are a reference sheet, not a step of the
    /// guide — the bar offers the guide and Close, until another slide shows.
    pub(in crate::welcome::ui::guide) reference: bool,
    /// The guide is going away: [`WelcomeGuide::leave`] has run.
    pub(in crate::welcome::ui::guide) left: bool,
    /// What the window's size was made for: what it shows and the interface scale.
    pub(in crate::welcome::ui::guide) sized_for: (Mode, f32),
    /// The window's OS title as last set (it follows the mode and the interface language).
    pub(in crate::welcome::ui::guide) title: SharedString,
    pub(in crate::welcome::ui::guide) _subscriptions: Vec<Subscription>,
}
