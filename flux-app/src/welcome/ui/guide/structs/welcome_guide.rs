use gpui::{Entity, FocusHandle, SharedString, Subscription};

use crate::base::motion;
use crate::welcome::ui::guide::{Mode, Slide};
use crate::welcome::ui::{claude, finish, languages, tour, whats_new};

pub struct WelcomeGuide {
    pub(in crate::welcome::ui::guide) focus_handle: FocusHandle,
    pub(crate) mode: Mode,
    pub(crate) slide: Slide,
    /// The side the slide came in from: 1 — the right (forward), -1 — the left (back).
    pub(in crate::welcome::ui::guide) direction: f32,
    /// The current slide came in from the side (`motion::Appear`); the one the window opened on
    /// is simply there.
    pub(in crate::welcome::ui::guide) moving: bool,
    /// The slide that was shown before: it fades out where it was, taking no input, as the new
    /// one comes in.
    pub(in crate::welcome::ui::guide) leaving: Option<motion::Leaving<Slide>>,
    /// The Languages slide: the catalog's languages, the chosen ones, their installs.
    pub(crate) languages: Entity<languages::LanguagesStep>,
    /// The Claude Code slide: the command line tool, the sign-in.
    pub(crate) claude: Entity<claude::ClaudeStep>,
    /// The tour's live tasks: done or not, the pictures' little shows.
    pub(crate) tasks: tour::Tasks,
    /// "All set": the recent projects.
    pub(crate) finish: finish::Finish,
    /// What's New: the notes of this version.
    pub(crate) notes: Option<whats_new::Notes>,
    /// The guide opened by itself on the first launch: closing it before "All set" leaves a hint.
    pub(in crate::welcome::ui::guide) first_launch: bool,
    /// Opened by Help → Keyboard Shortcuts: the keys are a reference sheet, not a step of the
    /// guide — the bar offers the guide and Close, until another slide shows.
    pub(in crate::welcome::ui::guide) reference: bool,
    /// The guide is going away: [`WelcomeGuide::leave`] has run.
    pub(in crate::welcome::ui::guide) left: bool,
    /// The interface scale the window's size was made for.
    pub(in crate::welcome::ui::guide) sized_for: f32,
    /// The window's OS title as last set (it follows the mode and the interface language).
    pub(in crate::welcome::ui::guide) title: SharedString,
    pub(in crate::welcome::ui::guide) _subscriptions: Vec<Subscription>,
}
