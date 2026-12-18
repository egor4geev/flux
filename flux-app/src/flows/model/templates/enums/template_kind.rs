/// Built-in templates offered in the Automations view ("+ New Flow").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TemplateKind {
    /// FluxGram message / mention / DM → Guard → QuotaRouter → Read-only Agent → Approval → send_message.
    TelegramResponder,
    /// Yandex Tracker summon / assignment → Guard → QuotaRouter → Read-only Agent → Approval → add_comment.
    TrackerSummon,
}
