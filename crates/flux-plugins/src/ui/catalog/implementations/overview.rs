use flux_plugin::catalog::IndexEntry;
use flux_plugin::registry::PluginSource;
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, div};

use crate::base::theme::Theme;
use crate::i18n::{lang_code, tr};
use crate::manager;
use crate::model::catalog::{language_names, readme_body, size_label};
use crate::ui::catalog::PluginCatalog;
use crate::ui::manager::feedback;

impl PluginCatalog {
    /// The description and the README, then the facts.
    pub(super) fn overview(&self, entry: &IndexEntry, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let theme = Theme::get(cx);
        let mut column = div().flex().flex_col().gap_4();
        if !entry.description.trim().is_empty() {
            column = column.child(
                div()
                    .text_color(ui.foreground)
                    .child(entry.translate(lang_code(), &entry.description).to_string()),
            );
        }
        if let Some(samples) = manager::theme_samples(&entry.id, cx) {
            column = column.child(samples);
        }
        if let Some(readme) = entry
            .readme
            .as_deref()
            .map(|readme| readme_body(readme, &entry.name, &entry.description))
            .filter(|readme| !readme.trim().is_empty())
        {
            column = column.child(crate::base::markdown::render(
                &crate::base::markdown::parse(&readme),
                ui.foreground,
                theme,
            ));
        }
        let mut facts: Vec<(&'static str, AnyElement)> = vec![
            (tr("Identifier"), manager::code_text(entry.id.clone(), ui)),
            (tr("Plugin API"), manager::code_text(entry.api.clone(), ui)),
            (
                tr("Download"),
                div()
                    .text_color(ui.text_muted)
                    .child(size_label(entry.size))
                    .into_any_element(),
            ),
        ];
        if let Some(updated) = &entry.updated {
            facts.push((
                tr("Updated"),
                div()
                    .text_color(ui.text_muted)
                    .child(updated.clone())
                    .into_any_element(),
            ));
        }
        if !entry.languages.is_empty() {
            let languages = language_names(entry);
            facts.push((
                tr("Languages"),
                div()
                    .text_color(ui.text_muted)
                    .child(languages)
                    .into_any_element(),
            ));
        }
        // Where its problems go (part 10.6), with the version installed here, if it is.
        let installed = self.plugins.read(cx).plugin(&entry.id);
        let report = feedback::PluginReport {
            id: entry.id.clone(),
            name: entry.name.clone(),
            version: installed
                .map(|plugin| plugin.entry.manifest.version.clone())
                .unwrap_or_else(|| entry.version.clone()),
            repository: entry.repository.clone(),
            bundled: installed.is_some_and(|plugin| plugin.source() == PluginSource::Bundled),
        };
        if let Some(link) = feedback::report_issue_link("catalog-report-issue", report, ui) {
            facts.push((tr("Feedback"), link));
        }
        column.child(manager::facts_view(facts, ui))
    }
}
