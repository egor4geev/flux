use crate::model::editor::ConditionOpChoice;
use flux_base::i18n::tr;

impl ConditionOpChoice {
    pub(crate) const ALL: &'static [Self] = &[
        Self::Contains,
        Self::Equals,
        Self::NotEquals,
        Self::In,
        Self::Exists,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Contains => tr("contains"),
            Self::Equals => tr("equals"),
            Self::NotEquals => tr("not equals"),
            Self::In => tr("in list"),
            Self::Exists => tr("exists"),
        }
    }
}
