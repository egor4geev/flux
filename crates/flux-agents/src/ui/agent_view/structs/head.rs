use flux_base::icons::IconName;
use gpui::{AnyElement, Hsla, SharedString};

/// The card over a subagent's conversation: who it is, what it does now, Stop.
pub(crate) struct Head {
    pub(crate) icon: AnyElement,
    pub(crate) title: SharedString,
    /// Its kind, its model.
    pub(crate) meta: Vec<String>,
    /// How it goes: the mark (`None` — a pulsing dot, it works) and the words.
    pub(crate) mark: Option<IconName>,
    pub(crate) color: Hsla,
    pub(crate) state: SharedString,
    /// How far it got, what it took.
    pub(crate) totals: Option<String>,
    /// The folder it works in, when that is its own.
    pub(crate) place: Option<AnyElement>,
    pub(crate) stop: Option<AnyElement>,
}
