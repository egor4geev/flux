use crate::base::icons::IconSource;
use crate::base::model::icon_themes::ColorRef;

/// One icon of a set.
#[derive(Debug, Clone)]
pub(in crate::base::model::icon_themes) struct Entry {
    pub(in crate::base::model::icon_themes) source: IconSource,
    /// The color of a monochrome icon; none — a full-color SVG.
    pub(in crate::base::model::icon_themes) color: Option<ColorRef>,
    /// The color tints take for a full-color icon (a tab's badge); `text-muted` by default.
    pub(in crate::base::model::icon_themes) tint: Option<ColorRef>,
}
