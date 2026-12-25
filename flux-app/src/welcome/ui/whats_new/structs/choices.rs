use crate::base::settings::FirstPanel;

/// What What's New lets one choose: applied by its button only.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Choices {
    /// What a project opens with, and whether the console stands on the left then.
    pub(in crate::welcome::ui::whats_new) first: FirstPanel,
    pub(in crate::welcome::ui::whats_new) console: bool,
    /// Low rows and smaller icons.
    pub(in crate::welcome::ui::whats_new) compact: bool,
    /// What's New shows after an update.
    pub(in crate::welcome::ui::whats_new) after_updates: bool,
}
