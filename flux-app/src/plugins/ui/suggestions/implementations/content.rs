use gpui::App;

use crate::i18n::trf;
use crate::plugins::catalog as plugin_catalog;
use crate::plugins::ui::suggestions::{Content, Links, Suggestion};

impl Content {
    pub(in crate::plugins::ui::suggestions) fn new(suggestion: Suggestion, cx: &App) -> Self {
        let progress = plugin_catalog::progress(&suggestion.entry.id, cx);
        let text = match &progress {
            Some(progress) => trf(
                "Installing “{0}”: {1}",
                &[
                    &suggestion
                        .entry
                        .translate(crate::i18n::lang_code(), &suggestion.entry.name),
                    &progress.label(),
                ],
            ),
            None => trf("Plugins supporting {0} files found.", &[&suggestion.kind]),
        };
        let links = match progress {
            Some(progress) if !progress.installing() => Links::Cancel,
            Some(_) => Links::Busy,
            None => Links::Offer,
        };
        Self {
            suggestion,
            text,
            links,
        }
    }
}
