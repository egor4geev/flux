//! Settings → Memory (release 0.9.0): the memory report on a page — how much memory Flux takes
//! now and at its peak, with the programs it started; what its memory is made of; those programs
//! by who started them; the plugins; the grammars; the windows and screens. Copy and Save to File…
//! give the report as text ([`MemoryReport::to_text`]) for a bug report, and a switch shows Flux's
//! memory in the status bar ([`crate::app::memory_status`]). Help → Memory Report ([`ShowMemoryReport`])
//! opens Settings here.
//!
//! The page refreshes every [`REFRESH`] while it shows; nothing runs while it doesn't (the task
//! lives with [`MemorySettingsPage::set_shown`]). The report is asked from a task, not from a
//! render or a listener: it reads every window, and the window being updated can't be read.

use std::path::PathBuf;
use std::time::Duration;

use flux_platform::memory::MemoryKind;
use flux_platform::paths::tilde;
use flux_plugin::memory::PluginMemory;
use gpui::{
    ClickEvent, ClipboardItem, Context, Div, FontWeight, Hsla, IntoElement, Render, SharedString,
    Task, Window, actions, div, prelude::*, px, relative,
};

use crate::app::memory_report::{self, ChildGroup, GrammarLine, MemoryReport, OwnerKind};
use crate::app::update_settings::{card, switch_row};
use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::settings;
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::{tr, trf, trn};
use crate::media::image_memory::ImageCacheFacts;

actions!(
    help,
    [
        /// Help → Memory Report: Settings open on Memory.
        ShowMemoryReport,
    ]
);

/// How often the page asks for a new report while it shows.
const REFRESH: Duration = Duration::from_secs(2);
/// The columns of numbers: fixed, so that a refresh moves nothing.
const VALUE_WIDTH: f32 = 76.;
const COUNT_WIDTH: f32 = 96.;
/// The bar of a part of the memory, as long as the part is of the whole.
const BAR_WIDTH: f32 = 140.;
/// The labels of the windows' and screens' rows.
const LABEL_WIDTH: f32 = 120.;

/// The page, made when Settings first show it.
pub struct MemorySettingsPage {
    /// The last report; `None` until the first one comes.
    report: Option<MemoryReport>,
    /// Asks for a report every [`REFRESH`] while the page shows.
    refresh: Option<Task<()>>,
    copied: ui::Copied,
    /// What Save to File… did last: where the report went, or why it couldn't.
    saved: Option<Result<PathBuf, String>>,
}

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

/// "640 MB"; under 10 MB with a decimal: "4.2 MB". Megabytes as the system's monitor counts them
/// (1 MB = 1024 KB).
pub fn size_label(bytes: u64) -> String {
    let megabytes = bytes as f64 / (1024. * 1024.);
    let number = if megabytes < 10. {
        format!("{megabytes:.1}")
    } else {
        format!("{megabytes:.0}")
    };
    trf("{0} MB", &[&number])
}

/// The name Save to File… suggests: "Flux memory report 2026-12-17.txt".
fn file_name((year, month, day): (i64, u32, u32)) -> String {
    format!(
        "{} {year:04}-{month:02}-{day:02}.txt",
        tr("Flux memory report")
    )
}

/// Today's local date.
fn today() -> (i64, u32, u32) {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64);
    let local = seconds + i64::from(flux_platform::time::local_utc_offset(seconds));
    let (year, month, day, ..) = flux_platform::time::civil(local);
    (year, month, day)
}

/// A number on top: its label, and the value large (`main`) or as the others; "—" until known.
fn tile(label: &'static str, bytes: Option<u64>, main: bool, ui: UiColors) -> Div {
    div()
        .flex_1()
        .min_w(px(140.))
        .flex()
        .flex_col()
        .gap_0p5()
        .px_3()
        .py_2()
        .child(
            div()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.dim)
                .child(label),
        )
        .child(
            div()
                .text_size(px(theme::TEXT_XL))
                .font_weight(if main {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if main { ui.foreground } else { ui.text_muted })
                .child(bytes.map_or_else(|| "—".to_string(), size_label)),
        )
}

/// A card's heading, with a summary on the right.
fn heading(title: &'static str, summary: Option<String>, ui: UiColors) -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .px_3()
        .pt_2()
        .pb_1()
        .child(div().flex_1().child(ui::section_label(title, ui)))
        .children(summary.map(|summary| {
            div()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.dim)
                .child(summary)
        }))
}

/// A row of a card: a label taking the room left, then fixed columns.
fn row(label: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .px_3()
        .min_h(px(28.))
        .child(div().flex_1().min_w_0().truncate().child(label))
}

/// A number in a column of its own: the same width whatever the value.
fn value(text: impl Into<SharedString>, width: f32, color: Hsla) -> Div {
    div()
        .flex_none()
        .w(px(width))
        .flex()
        .justify_end()
        .whitespace_nowrap()
        .text_color(color)
        .child(text.into())
}

/// The columns' titles over a table's rows.
fn columns(titles: &[(&'static str, f32)], ui: UiColors) -> Div {
    let mut header = div()
        .flex()
        .items_center()
        .gap_3()
        .px_3()
        .text_size(px(theme::TEXT_XS))
        .text_color(ui.dim)
        .child(div().flex_1());
    for (title, width) in titles {
        header = header.child(value(*title, *width, ui.dim));
    }
    header
}

/// A quiet line in place of an empty table.
fn empty(text: &'static str, ui: UiColors) -> Div {
    div()
        .px_3()
        .pb_2()
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.dim)
        .child(text)
}

/// What Flux's memory is made of, the largest first, Other last; each with a bar as long as its
/// share.
fn parts_card(report: &MemoryReport, ui: UiColors) -> Option<Div> {
    let process = report.process.as_ref()?;
    let title = match process.parts_of == process.total {
        true => tr("What it consists of"),
        false => tr("What the committed memory consists of"),
    };
    let whole = process.parts_of.max(1) as f32;
    let rows = process.parts.iter().map(|(kind, bytes)| {
        let other = *kind == MemoryKind::Other;
        let share = (*bytes as f32 / whole).clamp(0., 1.);
        row(div()
            .text_color(if other { ui.text_muted } else { ui.foreground })
            .child(memory_report::kind_name(*kind)))
        .child(
            div()
                .flex_none()
                .w(px(BAR_WIDTH))
                .h(px(6.))
                .rounded(px(3.))
                .bg(ui.hover)
                .child(
                    div()
                        .h_full()
                        .w(relative(share))
                        .rounded(px(3.))
                        .bg(if other { ui.dim } else { ui.accent }),
                ),
        )
        .child(value(size_label(*bytes), VALUE_WIDTH, ui.foreground))
    });
    let excess = (process.excess > 0).then(|| {
        empty(
            "The parts were read a moment after the total, so together they are a little more.",
            ui,
        )
    });
    Some(
        card(ui)
            .child(heading(title, None, ui))
            .children(rows)
            .children(excess)
            .child(div().h(px(4.))),
    )
}

/// The heap's data — allocated and not freed — and what holds it, each with a bar as long as its
/// share; `None` where the heap isn't counted.
fn heap_card(report: &MemoryReport, ui: UiColors) -> Option<Div> {
    let heap = report.heap?;
    let holders = report.heap_holders();
    let whole = heap.in_use.max(1) as f32;
    let last = holders.len().saturating_sub(1);
    let rows = holders
        .into_iter()
        .enumerate()
        .map(|(index, (name, bytes))| {
            let rest = index == last;
            let share = (bytes as f32 / whole).clamp(0., 1.);
            row(div()
                .text_color(if rest { ui.text_muted } else { ui.foreground })
                .child(name))
            .child(
                div()
                    .flex_none()
                    .w(px(BAR_WIDTH))
                    .h(px(6.))
                    .rounded(px(3.))
                    .bg(ui.hover)
                    .child(
                        div()
                            .h_full()
                            .w(relative(share))
                            .rounded(px(3.))
                            .bg(if rest { ui.dim } else { ui.accent }),
                    ),
            )
            .child(value(size_label(bytes), VALUE_WIDTH, ui.foreground))
        });
    Some(
        card(ui)
            .child(heading(
                tr("Heap"),
                Some(trf("{0} in use", &[&size_label(heap.in_use)])),
                ui,
            ))
            .children(rows)
            .child(div().h(px(4.))),
    )
}

/// Each window's graphics — its frames, path textures and atlases —, the buffers the windows share
/// and what Metal has allocated in all; `None` where the windows can't tell.
fn graphics_card(report: &MemoryReport, ui: UiColors) -> Option<Div> {
    let total = report.window_graphics()?;
    let mut rows = Vec::new();
    for (index, window) in report.facts.windows.iter().enumerate() {
        let Some(graphics) = &window.graphics else {
            continue;
        };
        let size = trf(
            "{0}×{1} pt, scale {2}",
            &[
                &format!("{:.0}", window.width),
                &format!("{:.0}", window.height),
                &window.scale,
            ],
        );
        rows.push(
            row(trf("Window {0} · {1}", &[&(index + 1), &size])).child(value(
                size_label(graphics.bytes(None)),
                VALUE_WIDTH,
                ui.foreground,
            )),
        );
        for line in memory_report::graphics_lines(graphics) {
            rows.push(
                row(div()
                    .pl_4()
                    .flex()
                    .gap_2()
                    .child(memory_report::purpose_name(line.purpose))
                    .child(
                        div()
                            .text_color(ui.dim)
                            .child(memory_report::graphics_detail(&line)),
                    ))
                .text_color(ui.text_muted)
                .child(value(
                    size_label(line.bytes),
                    VALUE_WIDTH,
                    ui.text_muted,
                )),
            );
        }
    }
    if total.shared > 0 {
        rows.push(row(tr("Instance buffers of all windows")).child(value(
            size_label(total.shared),
            VALUE_WIDTH,
            ui.foreground,
        )));
    }
    if let Some(device) = total.device {
        rows.push(
            row(tr("Metal in all, with the system's own"))
                .text_color(ui.text_muted)
                .child(value(size_label(device), VALUE_WIDTH, ui.text_muted)),
        );
    }
    Some(
        card(ui)
            .child(heading(
                tr("Window Graphics"),
                Some(size_label(total.total())),
                ui,
            ))
            .children(rows)
            .child(
                div()
                    .px_3()
                    .pt_1()
                    .pb_2()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(tr(
                        "While a window draws frame after frame — an animation, scrolling, an agent at work — the graphics driver holds working memory of its own on top of this, and gives it back a few seconds after the last frame.",
                    )),
            ),
    )
}

/// The decoded pictures, by the cache that holds them.
fn pictures_card(images: &[ImageCacheFacts], ui: UiColors) -> Div {
    let count: usize = images.iter().map(|cache| cache.images).sum();
    let bytes: u64 = images.iter().map(|cache| cache.bytes).sum();
    let summary = (!images.is_empty()).then(|| {
        format!(
            "{} · {}",
            trn(count, "{n} picture", "{n} pictures"),
            size_label(bytes)
        )
    });
    let rows = images.iter().map(|cache| {
        row(memory_report::image_cache_name(cache.cache))
            .child(value(
                trn(cache.images, "{n} picture", "{n} pictures"),
                COUNT_WIDTH,
                ui.dim,
            ))
            .child(value(size_label(cache.bytes), VALUE_WIDTH, ui.foreground))
    });
    card(ui)
        .child(heading(tr("Decoded Pictures"), summary, ui))
        .when(images.is_empty(), |card| {
            card.child(empty(tr("No pictures are held decoded."), ui))
        })
        .children(rows)
        .when(!images.is_empty(), |card| card.child(div().h(px(4.))))
}

/// The programs Flux started, by who started them, with their processes.
fn programs_card(children: &[ChildGroup], ui: UiColors) -> Div {
    let processes: usize = children.iter().map(|group| group.processes).sum();
    let bytes: u64 = children.iter().map(|group| group.bytes).sum();
    let summary = (!children.is_empty()).then(|| {
        format!(
            "{} · {}",
            trn(processes, "{n} process", "{n} processes"),
            size_label(bytes)
        )
    });
    let rows = children.iter().map(|group| {
        let label = match group.kind {
            Some(_) => group.label.clone(),
            None => trf("Other: {0}", &[&group.label]),
        };
        row(div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                icon(owner_icon(group.kind), ui.dim)
                    .flex_none()
                    .size(px(13.)),
            )
            .child(div().min_w_0().truncate().child(label)))
        .child(value(
            trn(group.processes, "{n} process", "{n} processes"),
            COUNT_WIDTH,
            ui.dim,
        ))
        .child(value(size_label(group.bytes), VALUE_WIDTH, ui.foreground))
    });
    card(ui)
        .child(heading(tr("Programs Flux started"), summary, ui))
        .when(children.is_empty(), |card| {
            card.child(empty(tr("No programs are running."), ui))
        })
        .children(rows)
        .when(!children.is_empty(), |card| card.child(div().h(px(4.))))
}

fn owner_icon(kind: Option<OwnerKind>) -> IconName {
    match kind {
        Some(OwnerKind::Agent) => IconName::Agent,
        Some(OwnerKind::Terminal) => IconName::Terminal,
        Some(OwnerKind::LanguageServer) => IconName::Command,
        Some(OwnerKind::Plugin) => IconName::Puzzle,
        None => IconName::More,
    }
}

/// Each plugin's instance: its memory now and at its peak, and its compiled code ("—" when
/// another instance counts the same code: a plugin's instances share it).
fn plugins_card(plugins: &[PluginMemory], ui: UiColors) -> Div {
    let memory: usize = plugins.iter().map(|plugin| plugin.memory).sum();
    let code: usize = plugins.iter().map(|plugin| plugin.code).sum();
    let none = plugins.is_empty();
    let summary = (!none).then(|| size_label((memory + code) as u64));
    let mut plugins: Vec<&PluginMemory> = plugins.iter().collect();
    plugins.sort_by_key(|plugin| std::cmp::Reverse(plugin.memory));
    let rows = plugins.into_iter().map(|plugin| {
        row(memory_report::plugin_label(plugin))
            .child(value(
                size_label(plugin.memory as u64),
                VALUE_WIDTH,
                ui.foreground,
            ))
            .child(value(size_label(plugin.peak as u64), VALUE_WIDTH, ui.dim))
            .child(value(
                if plugin.code == 0 {
                    "—".into()
                } else {
                    size_label(plugin.code as u64)
                },
                VALUE_WIDTH,
                ui.dim,
            ))
    });
    card(ui)
        .child(heading(tr("Plugins"), summary, ui))
        .when(none, |card| {
            card.child(empty(tr("No plugins are running."), ui))
        })
        .when(!none, |card| {
            card.child(columns(
                &[
                    (tr("Memory"), VALUE_WIDTH),
                    (tr("Peak"), VALUE_WIDTH),
                    (tr("Code"), VALUE_WIDTH),
                ],
                ui,
            ))
        })
        .children(rows)
        .child(div().h(px(4.)))
}

/// The grammars' stores (an estimate of their memory) and, by language, the tabs and their trees.
fn grammars_card(stores: usize, grammars: &[GrammarLine], ui: UiColors) -> Div {
    let summary = trf(
        "{0}, about {1}",
        &[
            &trn(stores, "{n} store", "{n} stores"),
            &size_label(stores as u64 * flux_syntax::STORE_ESTIMATE),
        ],
    );
    let rows = grammars.iter().map(|line| {
        row(line.name.clone())
            .child(value(line.tabs.to_string(), VALUE_WIDTH, ui.foreground))
            .child(value(line.nodes.to_string(), COUNT_WIDTH, ui.foreground))
            .child(value(line.stores.to_string(), VALUE_WIDTH, ui.foreground))
    });
    card(ui)
        .child(heading(tr("Grammars"), Some(summary), ui))
        .when(grammars.is_empty(), |card| {
            card.child(empty(tr("No files with a grammar are open."), ui))
        })
        .when(!grammars.is_empty(), |card| {
            card.child(columns(
                &[
                    (tr("Tabs"), VALUE_WIDTH),
                    (tr("Tree nodes"), COUNT_WIDTH),
                    (tr("Stores"), VALUE_WIDTH),
                ],
                ui,
            ))
        })
        .children(rows)
        .child(
            div()
                .px_3()
                .pt_1()
                .pb_2()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.dim)
                .child(tr(
                    "A store is a grammar's working memory: each tab has its own, an embedded language adds one. Its size is an estimate.",
                )),
        )
}

/// The windows with their sizes and scale, the screens, and how long Flux has been running.
fn screens_card(report: &MemoryReport, ui: UiColors) -> Div {
    let windows: Vec<String> = report
        .facts
        .windows
        .iter()
        .map(|window| {
            trf(
                "{0}×{1} pt, scale {2}",
                &[
                    &format!("{:.0}", window.width),
                    &format!("{:.0}", window.height),
                    &window.scale,
                ],
            )
        })
        .collect();
    let screens: Vec<String> = report
        .facts
        .screens
        .iter()
        .map(|(width, height)| {
            trf(
                "{0}×{1} pt",
                &[&format!("{width:.0}"), &format!("{height:.0}")],
            )
        })
        .collect();
    let mut facts: Vec<(&'static str, Vec<String>)> =
        vec![(tr("Windows"), windows), (tr("Screens"), screens)];
    if let Some(uptime) = report.uptime {
        facts.push((
            tr("Uptime"),
            vec![crate::agents::transcript::format_duration(uptime)],
        ));
    }
    card(ui)
        .child(heading(tr("Windows and Screens"), None, ui))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1p5()
                .px_3()
                .pt_1()
                .pb_2()
                .children(facts.into_iter().map(|(label, values)| {
                    div()
                        .flex()
                        .items_start()
                        .gap_3()
                        .child(
                            div()
                                .flex_none()
                                .w(px(LABEL_WIDTH))
                                .text_color(ui.dim)
                                .child(label),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .children(values.into_iter().map(|value| div().child(value))),
                        )
                })),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_whole_megabytes_from_ten_on() {
        assert_eq!(size_label(0), "0.0 MB");
        assert_eq!(size_label(300 << 10), "0.3 MB");
        assert_eq!(size_label((42 << 20) / 10), "4.2 MB");
        assert_eq!(size_label(10 << 20), "10 MB");
        assert_eq!(size_label((640 << 20) + (700 << 10)), "641 MB");
        assert_eq!(size_label(1500 << 20), "1500 MB");
    }

    #[test]
    fn the_file_is_named_by_the_date() {
        assert_eq!(
            file_name((2026, 12, 7)),
            "Flux memory report 2026-12-07.txt"
        );
    }
}
