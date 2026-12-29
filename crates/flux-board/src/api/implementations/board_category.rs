use flux_base::i18n::tr;
use flux_base::icons::IconName;

use crate::api::gallery::BoardCategory;

impl BoardCategory {
    /// Categories offered in the Kind filter menu in display order.
    pub const FILTER_ALL: [Self; 6] = [
        Self::Dashboard,
        Self::Page,
        Self::Analysis,
        Self::Scene3d,
        Self::Video,
        Self::Memo,
    ];

    /// Localized display label for the category.
    pub fn label(self) -> &'static str {
        match self {
            Self::Dashboard => tr("Dashboard"),
            Self::Page => tr("Page"),
            Self::Analysis => tr("Breakdown"),
            Self::Scene3d => tr("3D"),
            Self::Video => tr("Video"),
            Self::Memo => tr("Quick note"),
            Self::Board => tr("Board"),
        }
    }

    /// Fallback icon shown when a board has no snapshot yet.
    pub fn icon(self) -> IconName {
        match self {
            Self::Dashboard => IconName::Gauge,
            Self::Page => IconName::Globe,
            Self::Analysis => IconName::Shield,
            Self::Scene3d => IconName::LayoutSplit,
            Self::Video => IconName::Play,
            Self::Memo => IconName::Note,
            Self::Board => IconName::Easel,
        }
    }
}
