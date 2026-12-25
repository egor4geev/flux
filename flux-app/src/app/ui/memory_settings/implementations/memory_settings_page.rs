use std::collections::HashSet;
use std::time::Duration;

use flux_platform::paths::tilde;
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, ClipboardItem, Context, Div, FontWeight, IntoElement, Render, Window,
    div, px,
};

use crate::app::memory_report::{self, MemoryReport};
use crate::app::ui::memory_settings::{
    Folded, MemorySettingsPage, Part, file_name, folded, params, tile, today,
};
use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::params::{ParamList, Section, card, column, note};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::{tr, trf};

/// How often the page asks for a new report while it shows.
pub(in crate::app::ui::memory_settings) const REFRESH: Duration = Duration::from_secs(2);

impl MemorySettingsPage {
    pub fn new(_window: &mut Window, _cx: &mut Context<Self>) -> Self {
        Self {
            report: None,
            refresh: None,
            open: HashSet::from([Part::Consists]),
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

    /// The numbers on top.
    fn render_tiles(&self, ui: UiColors) -> Div {
        let report = self.report.as_ref();
        let process = report.and_then(|report| report.process.as_ref());
        let mut tiles = vec![
            tile(tr("Flux now"), process.map(|p| p.total), true, ui),
            tile(tr("Peak"), process.and_then(|p| p.peak), false, ui),
            tile(
                tr("With its programs"),
                report.and_then(MemoryReport::with_programs),
                false,
                ui,
            ),
        ];
        if let Some(committed) = process.and_then(|p| p.committed) {
            tiles.push(tile(tr("Committed"), Some(committed), false, ui));
        }
        // macOS doesn't tell it of the process: what Metal has given Flux.
        let video = process.and_then(|p| p.video).or_else(|| {
            let graphics = report.and_then(MemoryReport::window_graphics)?;
            graphics.device
        });
        if let Some(video) = video {
            tiles.push(tile(tr("Video memory"), Some(video), false, ui));
        }
        // They wrap in a narrow window: every tile has its lines, those at the card's edges are cut off.
        let tiles = tiles
            .into_iter()
            .map(|tile| tile.border_l_1().border_t_1().border_color(ui.divider));
        div().w_full().overflow_hidden().child(
            div()
                .ml(px(-1.))
                .mt(px(-1.))
                .flex()
                .flex_wrap()
                .children(tiles),
        )
    }

    /// A part: its line folds and unfolds it.
    fn render_part(&self, part: Folded, cx: &Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let open = self.open.contains(&part.part);
        let arrow = match open {
            true => IconName::ChevronDown,
            false => IconName::ChevronRight,
        };
        let key = part.part;
        let head = div()
            .id(("memory-part", key as usize))
            .w_full()
            .min_h(px(42.))
            .flex()
            .items_center()
            .gap(px(9.))
            .px(px(14.))
            .cursor_pointer()
            .hover(move |head| head.bg(ui.hover))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if !this.open.remove(&key) {
                    this.open.insert(key);
                }
                cx.notify();
            }))
            .child(icon(arrow, ui.text_muted).flex_none().size(px(12.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(part.title),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(part.summary),
            );
        div()
            .w_full()
            .child(head)
            .when(open, |row| row.child(part.body))
            .into_any_element()
    }

    /// Copy, Save to File… and how long the report took.
    fn render_buttons(&self, cx: &Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let ready = self.report.is_some();
        let copy = ui::copy_text_button("memory-copy", &self.copied, tr("Copy Report"), ui);
        let copy = copy.tooltip(ui::tooltip(
            tr("The report as text, with the version and the system — for a bug report"),
            None,
        ));
        let save = ui::text_icon_button("memory-save", IconName::Download, tr("Save to File…"), ui);
        let took = self.report.as_ref().map(|report| {
            let took = crate::agents::transcript::format_duration(report.took);
            trf("Collected in {0}", &[&took])
        });
        let (words, color) = match &self.saved {
            Some(Ok(path)) => (Some(trf("Saved: {0}", &[&tilde(path)])), ui.dim),
            Some(Err(error)) => (Some(trf("Couldn't save: {0}", &[error])), ui.error),
            None => (took, ui.dim),
        };
        div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(ui::available(copy, ready).when(ready, |button| {
                button.on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.copy(cx)))
            }))
            .child(ui::available(save, ready).when(ready, |button| {
                button.on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.save(cx)))
            }))
            .child(
                div()
                    .flex_1()
                    .min_w(px(140.))
                    .flex()
                    .justify_end()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(color)
                    .children(words.map(|words| div().truncate().child(words))),
            )
    }
}

impl Render for MemorySettingsPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let unavailable = self
            .report
            .as_ref()
            .is_some_and(|report| report.process.is_none());
        let parts = match &self.report {
            Some(report) => folded(report, ui),
            None => Vec::new(),
        };
        let parts: Vec<AnyElement> = parts
            .into_iter()
            .map(|part| self.render_part(part, cx))
            .collect();
        let report = Section::new("")
            .child(card([self.render_tiles(ui).into_any_element()], ui))
            .when(unavailable, |section| {
                section.child(note(
                    tr("This system doesn't tell how much memory Flux takes."),
                    ui,
                ))
            })
            .when(!parts.is_empty(), |section| section.child(card(parts, ui)))
            .child(self.render_buttons(cx));
        column().child(report).child(ParamList::new(params(cx)))
    }
}
