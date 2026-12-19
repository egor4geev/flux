use std::time::Duration;

use flux_platform::paths::tilde;
use gpui::prelude::*;
use gpui::{
    ClickEvent, ClipboardItem, Context, Div, FontWeight, IntoElement, Render, Window, div, px,
};

use crate::app::memory_report::{self, MemoryReport};
use crate::app::ui::memory_settings::{
    MemorySettingsPage, file_name, grammars_card, graphics_card, heap_card, parts_card,
    pictures_card, plugins_card, programs_card, screens_card, tile, today,
};
use crate::app::update_settings::{card, switch_row};
use crate::base::theme::{self, Theme};
use crate::base::{components as ui, settings};
use crate::i18n::{tr, trf};

/// How often the page asks for a new report while it shows.
pub(in crate::app::ui::memory_settings) const REFRESH: Duration = Duration::from_secs(2);

impl MemorySettingsPage {
    pub fn new(_window: &mut Window, _cx: &mut Context<Self>) -> Self {
        Self {
            report: None,
            refresh: None,
            copied: ui::Copied::default(),
            saved: None,
        }
    }

    /// The page came into sight (a report now, then every [`REFRESH`]) or left it (the refresh
    /// stops).
    pub fn set_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        if !shown {
            self.refresh = None;
            return;
        }
        if self.refresh.is_some() {
            return;
        }
        self.refresh = Some(cx.spawn(async move |this, cx| {
            loop {
                let Ok(report) = cx.update(memory_report::report) else {
                    return;
                };
                let report = report.await;
                let shown = this.update(cx, |this, cx| {
                    this.report = Some(report);
                    cx.notify();
                });
                if shown.is_err() {
                    return;
                }
                cx.background_executor().timer(REFRESH).await;
            }
        }));
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        let Some(report) = &self.report else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(report.to_text()));
        self.copied.now(cx);
    }

    /// Save to File…: the system's panel, then the text written in the background; the page says
    /// where it went or why it couldn't.
    fn save(&mut self, cx: &mut Context<Self>) {
        let Some(report) = &self.report else {
            return;
        };
        let text = report.to_text();
        let name = file_name(today());
        let target = cx.prompt_for_new_path(
            &crate::media::image_view::default_save_directory(),
            Some(&name),
        );
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = target.await else {
                return;
            };
            let written = cx
                .background_spawn({
                    let path = path.clone();
                    async move { std::fs::write(&path, text) }
                })
                .await;
            if let Err(error) = &written {
                log::warn!("couldn't save the memory report: {error}");
            }
            this.update(cx, |this, cx| {
                this.saved = Some(written.map(|_| path).map_err(|error| error.to_string()));
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The numbers on top, the buttons and the time the report took.
    fn render_summary(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let report = self.report.as_ref();
        let process = report.and_then(|report| report.process.as_ref());
        let mut tiles = vec![
            tile(tr("Flux now"), process.map(|p| p.total), true, ui),
            tile(tr("Peak"), process.and_then(|p| p.peak), false, ui),
            tile(
                tr("Flux and its programs"),
                report.and_then(MemoryReport::with_programs),
                false,
                ui,
            ),
        ];
        if let Some(committed) = process.and_then(|p| p.committed) {
            tiles.push(tile(tr("Committed"), Some(committed), false, ui));
        }
        if let Some(video) = process.and_then(|p| p.video) {
            tiles.push(tile(tr("Video memory"), Some(video), false, ui));
        }
        let unavailable = report.is_some_and(|report| report.process.is_none());
        let saved = self.saved.as_ref().map(|saved| {
            let (text, color) = match saved {
                Ok(path) => (trf("Saved: {0}", &[&tilde(path)]), ui.dim),
                Err(error) => (trf("Couldn't save: {0}", &[error]), ui.error),
            };
            div()
                .px_3()
                .text_size(px(theme::TEXT_SM))
                .text_color(color)
                .child(text)
        });
        let took = report.map(|report| {
            trf(
                "Collected in {0}",
                &[&crate::agents::transcript::format_duration(report.took)],
            )
        });
        let buttons = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .px_3()
            .pt_1()
            .pb_2()
            .child(
                ui::copy_button("memory-copy", &self.copied, ui)
                    .tooltip(ui::tooltip(
                        tr("The report as text, with the version and the system — for a bug report"),
                        None,
                    ))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.copy(cx))),
            )
            .child(
                ui::text_button("memory-save", tr("Save to File…"), false, ui)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.save(cx))),
            )
            .child(div().flex_1())
            .children(took.map(|took| {
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(took)
            }));
        card(ui)
            .child(div().flex().flex_wrap().gap_1().children(tiles))
            .when(unavailable, |card| {
                card.child(
                    div()
                        .px_3()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.dim)
                        .child(tr("This system doesn't tell how much memory Flux takes.")),
                )
            })
            .child(buttons)
            .children(saved.map(|saved| saved.pb_2()))
    }

    fn render_status_switch(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let on = settings::memory_in_status_bar(cx);
        card(ui).child(
            switch_row(
                "memory-status-bar",
                tr("Show memory in the status bar"),
                tr("Flux's memory in every window, updated every 5 seconds. A click opens this report."),
                on,
                ui,
            )
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                settings::set_memory_in_status_bar(!on, cx);
                cx.notify();
            })),
        )
    }
}

impl Render for MemorySettingsPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let header = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_size(px(theme::TEXT_LG))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Memory")),
            )
            .child(div().text_color(ui.text_muted).child(tr(
                "How much memory Flux takes and what holds it. The numbers refresh every 2 seconds while this page is open.",
            )));
        let details = self.report.as_ref().map(|report| {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .children(parts_card(report, ui))
                .children(heap_card(report, ui))
                .children(graphics_card(report, ui))
                .child(programs_card(&report.children, ui))
                .child(plugins_card(&report.plugins, ui))
                .child(pictures_card(&report.facts.images, ui))
                .child(grammars_card(report.stores, &report.grammars, ui))
                .child(screens_card(report, ui))
        });
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(header)
            .child(self.render_summary(cx))
            .child(self.render_status_switch(cx))
            .children(details)
    }
}
