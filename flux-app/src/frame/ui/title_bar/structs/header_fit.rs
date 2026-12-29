/// What the title bar has room for in a window of a certain width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeaderFit {
    /// The file search as a field of this width; `None` — as a button.
    pub search: Option<f32>,
    /// The field stands in the middle of the window, not next to the buttons.
    pub centered: bool,
    /// The field names its keys.
    pub keys: bool,
    /// The longest name of the project and of the branch; `None` — the icon alone.
    pub project: Option<f32>,
    pub branch: Option<f32>,
    /// Whether the branch chip is shown at all (hidden first in narrow windows to keep the Run
    /// capsule visible).
    pub show_branch: bool,
    /// Maximum width of the run target label inside the title bar Run capsule.
    pub run_name_max: f32,
}
