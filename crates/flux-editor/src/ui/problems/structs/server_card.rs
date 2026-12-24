use crate::lsp::ServerKey;
use flux_base::components::NoticeKind;

/// What the panel says of a server that doesn't check the code, with the way out.
#[derive(Debug)]
pub(in crate::ui::problems) struct ServerCard {
    pub(in crate::ui::problems) key: ServerKey,
    pub(in crate::ui::problems) kind: NoticeKind,
    pub(in crate::ui::problems) title: String,
    pub(in crate::ui::problems) detail: String,
    /// The button that starts it again: Restart, Start.
    pub(in crate::ui::problems) start: &'static str,
    pub(in crate::ui::problems) has_log: bool,
}
