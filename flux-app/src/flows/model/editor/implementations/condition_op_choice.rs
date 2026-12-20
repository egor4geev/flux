use crate::flows::model::editor::ConditionOpChoice;
use crate::i18n::tr;

impl ConditionOpChoice {
    pub(in crate::flows) const ALL: &'static [Self] = &[
        Self::Contains,
        Self::Equals,
        Self::NotEquals,
        Self::In,
        Self::Exists,
    ];

    pub(in crate::flows) fn label(self) -> &'static str {
        match self {
            Self::Contains => tr("contains"),
            Self::Equals => tr("equals"),
            Self::NotEquals => tr("not equals"),
            Self::In => tr("in list"),
            Self::Exists => tr("exists"),
        }
    }
}
