use crate::flows::ui::targets::BoundLabel;
use crate::i18n::tr;

impl BoundLabel {
    pub(in crate::flows::ui) fn text(&self) -> String {
        match self {
            BoundLabel::Known { title, .. } => title.clone(),
            BoundLabel::Hidden => tr("Hidden chat").to_string(),
            BoundLabel::Unavailable => tr("Chat unavailable").to_string(),
        }
    }

    pub(in crate::flows::ui) fn is_private(&self) -> bool {
        matches!(
            self,
            BoundLabel::Known { private: true, .. } | BoundLabel::Hidden
        )
    }
}
