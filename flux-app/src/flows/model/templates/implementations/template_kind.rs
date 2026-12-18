use crate::flows::model::templates::TemplateKind;
use crate::i18n::tr;

impl TemplateKind {
    pub fn title(self) -> &'static str {
        match self {
            TemplateKind::TelegramResponder => tr("Telegram Responder"),
            TemplateKind::TrackerSummon => tr("Tracker Summon"),
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            TemplateKind::TelegramResponder => {
                tr("Draft replies to Telegram mentions or direct messages with your approval")
            }
            TemplateKind::TrackerSummon => {
                tr("Analyze Yandex Tracker summons and draft a comment with your approval")
            }
        }
    }

    pub(in crate::flows::model::templates) fn base_id(self) -> &'static str {
        match self {
            TemplateKind::TelegramResponder => "telegram-responder",
            TemplateKind::TrackerSummon => "tracker-summon",
        }
    }
}
