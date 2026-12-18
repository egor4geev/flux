use crate::flows::ui::editor::ConditionOpChoice;
use crate::i18n::tr;

impl ConditionOpChoice {
    pub(in crate::flows::ui) const ALL: &'static [Self] = &[
        Self::Contains,
        Self::Equals,
        Self::NotEquals,
        Self::In,
        Self::Exists,
    ];

    pub(in crate::flows::ui) fn label(self) -> &'static str {
        match self {
            Self::Contains => tr("contains"),
            Self::Equals => tr("equals"),
            Self::NotEquals => tr("not equals"),
            Self::In => tr("in list"),
            Self::Exists => tr("exists"),
        }
    }
}
