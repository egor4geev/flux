use crate::model::targets::BoundLabel;
use flux_base::i18n::tr;

impl BoundLabel {
    pub(crate) fn text(&self) -> String {
        match self {
            BoundLabel::Known { title, .. } => title.clone(),
            BoundLabel::Hidden => tr("Hidden chat").to_string(),
            BoundLabel::Unavailable => tr("Chat unavailable").to_string(),
        }
    }

    pub(crate) fn is_private(&self) -> bool {
        matches!(
            self,
            BoundLabel::Known { private: true, .. } | BoundLabel::Hidden
        )
    }
}
