use flux_platform::memory::MemoryKind;
use flux_plugin::memory::PluginMemory;
use gpui::prelude::*;
use gpui::{Div, div, px, relative};

use crate::app::memory_report::{self, ChildGroup, GrammarLine, MemoryReport, OwnerKind};
use crate::app::ui::memory_settings::{
    BAR_WIDTH, COUNT_WIDTH, LABEL_WIDTH, VALUE_WIDTH, columns, empty, heading, row, size_label,
    value,
};
use crate::app::update_settings::card;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, UiColors};
use crate::i18n::{tr, trf, trn};
use crate::media::image_memory::ImageCacheFacts;

/// What Flux's memory is made of, the largest first, Other last; each with a bar as long as its
/// share.
pub(in crate::app::ui::memory_settings) fn parts_card(
    report: &MemoryReport,
    ui: UiColors,
) -> Option<Div> {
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
pub(in crate::app::ui::memory_settings) fn heap_card(
    report: &MemoryReport,
    ui: UiColors,
) -> Option<Div> {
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
pub(in crate::app::ui::memory_settings) fn graphics_card(
    report: &MemoryReport,
    ui: UiColors,
) -> Option<Div> {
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
pub(in crate::app::ui::memory_settings) fn pictures_card(
    images: &[ImageCacheFacts],
    ui: UiColors,
) -> Div {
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
pub(in crate::app::ui::memory_settings) fn programs_card(
    children: &[ChildGroup],
    ui: UiColors,
) -> Div {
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
pub(in crate::app::ui::memory_settings) fn plugins_card(
    plugins: &[PluginMemory],
    ui: UiColors,
) -> Div {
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
pub(in crate::app::ui::memory_settings) fn grammars_card(
    stores: usize,
    grammars: &[GrammarLine],
    ui: UiColors,
) -> Div {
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
pub(in crate::app::ui::memory_settings) fn screens_card(
    report: &MemoryReport,
    ui: UiColors,
) -> Div {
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
