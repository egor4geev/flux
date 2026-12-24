use serde::Deserialize;

use crate::project::model::new_project::{BadgeHue, IdentifierKind, PresetGroup, Replacement};

/// A preset of a new project: its `preset.toml` and the files. The texts are in English, for
/// [`tr`](crate::i18n::tr).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Preset {
    /// Stable: never reused for another preset.
    pub(crate) id: String,
    pub(crate) group: PresetGroup,
    pub(crate) title: String,
    /// The second line of its row in the list.
    pub(crate) brief: String,
    /// What it is and what it needs, over the list of files.
    pub(crate) description: String,
    /// `icon:<name>` or a few letters.
    pub(in crate::project::model::new_project) badge: String,
    #[serde(default)]
    pub(crate) hue: BadgeHue,
    pub(crate) identifier: Option<IdentifierKind>,
    /// The file that opens with the project.
    pub(crate) entry: Option<String>,
    /// The commands for the user to run; Flux runs none of them.
    #[serde(default)]
    pub(in crate::project::model::new_project) steps: Vec<String>,
    /// The commands on Windows, where they differ.
    #[serde(default)]
    pub(in crate::project::model::new_project) steps_windows: Vec<String>,
    /// What to do next, in words, when it isn't a command.
    pub(crate) hint: Option<String>,
    #[serde(default, rename = "replace")]
    pub(in crate::project::model::new_project) replacements: Vec<Replacement>,
    /// Paths in the project and the texts, before the project's name is in them.
    #[serde(skip)]
    pub(in crate::project::model::new_project) files: &'static [(&'static str, &'static str)],
}
