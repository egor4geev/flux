use gpui::{Hsla, SharedString};

use crate::ui::composer::Picker;
use flux_base::icons::IconName;

/// A button of the row under the field: its icon, its label when it fits.
pub(in crate::ui::composer) struct ChoiceLook {
    pub(in crate::ui::composer) picker: Picker,
    pub(in crate::ui::composer) glyph: Option<(IconName, Hsla)>,
    pub(in crate::ui::composer) label: Option<SharedString>,
    pub(in crate::ui::composer) color: Hsla,
    pub(in crate::ui::composer) tint: Option<Hsla>,
    pub(in crate::ui::composer) chevron: bool,
    pub(in crate::ui::composer) tooltip: SharedString,
    pub(in crate::ui::composer) keys: Option<SharedString>,
    /// It gives way when the row is still too long.
    pub(in crate::ui::composer) shrinks: bool,
}
