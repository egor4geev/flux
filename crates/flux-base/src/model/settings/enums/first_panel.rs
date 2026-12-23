/// What a project opens with (Settings → Appearance → Panels, "Start with").
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FirstPanel {
    /// A chat in the middle, the console of agents on the left ([`PanelsSettings::console`]).
    ///
    /// [`PanelsSettings::console`]: crate::model::settings::PanelsSettings::console
    #[default]
    Agents,
    /// The project's files, as before 0.10.0.
    Files,
}
