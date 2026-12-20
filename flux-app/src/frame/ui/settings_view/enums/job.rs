use flux_lsp::install;

use crate::frame::model::settings_view::Operation;

#[derive(Debug, Clone)]
pub(in crate::frame::ui::settings_view) enum Job {
    Working {
        what: Operation,
        progress: Option<install::Progress>,
    },
    Failed(String),
}
