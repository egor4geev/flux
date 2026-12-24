//! The tabs of an installed plugin's card.

use std::ops::Range;

use flux_plugin::registry::PluginSource;
use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Div, ScrollStrategy, div, px, uniform_list};

use crate::api::PluginManagerEvent;
use crate::base::components as ui;
use crate::base::icons::IconName;
use crate::base::theme::{self, Theme};
use crate::i18n::{tr, trn};
use crate::model::manager::{
    ContributionNames, Shown, Tab, icon_theme_names, theme_names, translated,
};
use crate::services::manager::existing_log;
use crate::ui::manager::parts::tab_body;
use crate::ui::manager::{
    PluginManager, code_text, contribution_row, contribution_section, contribution_sections,
    contributions_list, facts_view, feedback, log_line, permissions_view, theme_samples,
};

impl PluginManager {
    pub(super) fn tab(&mut self, plugin: &Shown, cx: &mut Context<Self>) -> AnyElement {
        let body = match self.tab {
            Tab::Log => return self.log(plugin, cx).into_any_element(),
            Tab::Overview => self.overview(plugin, cx),
            Tab::Permissions => permissions_view(plugin.manifest(), Theme::ui(cx)),
            Tab::Contributions => self.contributions(plugin, cx),
        };
        tab_body(format!("plugin-tab-{}-{:?}", plugin.id, self.tab), body).into_any_element()
    }

    /// The description (Markdown), then the facts: the id, the API, the folder.
    fn overview(&self, plugin: &Shown, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let manifest = plugin.manifest();
        let description = translated(&plugin.entry, &manifest.description);
        let text = if description.trim().is_empty() {
            div()
                .text_color(ui.dim)
                .child(tr("The plugin has no description."))
                .into_any_element()
        } else {
            crate::base::markdown::render(
                &crate::base::markdown::parse(description),
                ui.foreground,
                Theme::get(cx),
            )
        };
        let mut facts: Vec<(&'static str, AnyElement)> = vec![
            (tr("Identifier"), code_text(manifest.id.clone(), ui)),
            (tr("Plugin API"), code_text(manifest.api.clone(), ui)),
        ];
        if let Some(dir) = plugin.entry.files.dir() {
            let path = dir.to_path_buf();
            facts.push((
                tr("Folder"),
                div()
                    .id("plugin-folder")
                    .min_w_0()
                    .truncate()
                    .font_family(theme::code_font())
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.accent_text)
                    .cursor_pointer()
                    .hover(|style| style.underline())
                    .tooltip(ui::tooltip(tr("Show in Finder"), None))
                    .on_click(move |_, _, cx| cx.reveal_path(&path))
                    .child(flux_platform::paths::tilde(dir))
                    .into_any_element(),
            ));
        }
        // Where its problems go (part 10.6): Flux's, the catalog's or the plugin's own tracker.
        let report = feedback::PluginReport {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            version: manifest.version.clone(),
            repository: manifest.repository.clone(),
            bundled: plugin.entry.source == PluginSource::Bundled,
        };
        if let Some(link) = feedback::report_issue_link("plugin-report-issue", report, ui) {
            facts.push((tr("Feedback"), link));
        }
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(text)
            .children(theme_samples(&plugin.id, cx))
            .child(facts_view(facts, ui))
    }

    /// What the plugin adds to the window: commands, tool windows, status bar items, languages,
    /// language servers, themes, icon sets, settings; what of them couldn't be read.
    fn contributions(&self, plugin: &Shown, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let manifest = plugin.manifest();
        let entry = plugin.entry.clone();
        let names = ContributionNames {
            themes: theme_names(plugin, crate::base::theme::available(cx)),
            icon_themes: icon_theme_names(plugin, crate::base::icon_themes::available()),
            problems: crate::base::contributions::problems(&plugin.id, cx),
        };
        let default_agent = crate::base::agent_registry::default_agent_name(cx);
        let translate = move |text: &str| {
            crate::agents::actions::substitute_agent_name(
                translated(&entry, text),
                default_agent.as_deref(),
            )
        };
        let mut sections = contribution_sections(manifest, &translate, names, ui);
        if !manifest.settings.is_empty() {
            let count = manifest.settings.len();
            let id = plugin.id.clone();
            let open = plugin.on().then(|| {
                div()
                    .id("plugin-open-settings")
                    .flex_none()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.accent_text)
                    .cursor_pointer()
                    .hover(|style| style.underline())
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                        cx.emit(PluginManagerEvent::OpenSettings(id.clone()))
                    }))
                    .child(tr("Open"))
            });
            sections.push(contribution_section(
                tr("Settings"),
                std::iter::once(
                    contribution_row(
                        IconName::Settings,
                        trn(count, "{n} setting", "{n} settings"),
                        None,
                        ui,
                    )
                    .children(open),
                ),
                ui,
            ));
        }
        contributions_list(sections, ui)
    }

    /// The plugin's log: the newest line at the bottom, followed as lines come.
    fn log(&mut self, plugin: &Shown, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let lines = plugin.log.lines();
        if lines.len() != self.log_lines.len() && !lines.is_empty() {
            self.log_scroll
                .scroll_to_item(lines.len() - 1, ScrollStrategy::Bottom);
        }
        self.log_lines = lines;
        let count = self.log_lines.len();
        let path = plugin.log.path();
        let log = plugin.log.clone();
        let toolbar = div()
            .flex_none()
            .px_3()
            .py_2()
            .flex()
            .items_center()
            .gap_1p5()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(trn(count, "{n} line", "{n} lines")),
            )
            .child(
                ui::text_button("plugin-log-clear", tr("Clear"), false, ui).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        log.clear();
                        this.log_lines.clear();
                        cx.notify()
                    },
                )),
            )
            .children(existing_log(path).map(|path| {
                ui::text_button("plugin-log-reveal", tr("Show in Finder"), false, ui)
                    .on_click(move |_, _, cx| cx.reveal_path(&path))
            }));
        let body = if count == 0 {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_color(ui.dim)
                .child(tr("Nothing in the log yet"))
                .into_any_element()
        } else {
            uniform_list(
                "plugin-log",
                count,
                cx.processor(|this, range: Range<usize>, _, cx| {
                    let ui = Theme::ui(cx);
                    range
                        .filter_map(|index| this.log_lines.get(index))
                        .map(|line| log_line(line, ui))
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(self.log_scroll.clone())
            .flex_1()
            .px_3()
            .pb_2()
            .into_any_element()
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(toolbar)
            .child(body)
    }
}
