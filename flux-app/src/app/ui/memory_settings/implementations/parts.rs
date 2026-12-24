//! The parts of the report under the numbers on top. Each says what 0.9.0's card said.

use flux_platform::memory::MemoryKind;
use flux_plugin::memory::PluginMemory;
use gpui::prelude::*;
use gpui::{div, px};

use crate::app::memory_report::{self, ChildGroup, GrammarLine, MemoryReport, OwnerKind};
use crate::app::ui::memory_settings::{
    COUNT_WIDTH, Folded, Part, VALUE_WIDTH, columns, empty, measured, remark, row, rows,
    size_label, value,
};
use crate::base::icons::{IconName, icon};
use crate::base::theme::UiColors;
use crate::i18n::{tr, trf, trn};
use crate::media::image_memory::ImageCacheFacts;

/// The parts there are something to say of, in the order of the page.
pub(in crate::app::ui::memory_settings) fn folded(
    report: &MemoryReport,
    ui: UiColors,
) -> Vec<Folded> {
    let known = [consists(report, ui), heap(report, ui), graphics(report, ui)];
    let always = [
        programs(&report.children, ui),
        plugins(&report.plugins, ui),
        pictures(&report.facts.images, ui),
        grammars(report.stores, &report.grammars, ui),
        windows(report, ui),
    ];
    known.into_iter().flatten().chain(always).collect()
}

/// What Flux's memory is made of, the largest first, Other last.
fn consists(report: &MemoryReport, ui: UiColors) -> Option<Folded> {
    let process = report.process.as_ref()?;
    let title = match process.parts_of == process.total {
        true => tr("What it consists of"),
        false => tr("What the committed memory consists of"),
    };
    let largest = process.parts.iter().map(|(_, bytes)| *bytes).max();
    let lines = process.parts.iter().map(|(kind, bytes)| {
        let other = *kind == MemoryKind::Other;
        let name = memory_report::kind_name(*kind);
        measured(name, *bytes, largest.unwrap_or_default(), other, ui)
    });
    let body = rows().children(lines).when(process.excess > 0, |body| {
        body.child(remark(
            tr("The parts were read a moment after the total, so together they are a little more."),
            ui,
        ))
    });
    Some(Folded {
        part: Part::Consists,
        title,
        summary: size_label(process.parts_of),
        body,
    })
}

/// The heap's data — allocated and not freed — and what holds it; `None` where the heap isn't counted.
fn heap(report: &MemoryReport, ui: UiColors) -> Option<Folded> {
    let heap = report.heap?;
    let holders = report.heap_holders();
    let last = holders.len().saturating_sub(1);
    let largest = holders.iter().map(|(_, bytes)| *bytes).max();
    let lines = holders
        .into_iter()
        .enumerate()
        .map(|(index, (name, bytes))| {
            measured(name, bytes, largest.unwrap_or_default(), index == last, ui)
        });
    Some(Folded {
        part: Part::Heap,
        title: tr("Heap"),
        summary: trf("{0} in use", &[&size_label(heap.in_use)]),
        body: rows().children(lines),
    })
}

/// Each window's graphics — its frames, path textures and atlases —, the buffers the windows share
/// and what Metal has allocated in all; `None` where the windows can't tell.
fn graphics(report: &MemoryReport, ui: UiColors) -> Option<Folded> {
    let total = report.window_graphics()?;
    let mut lines = Vec::new();
    for (index, window) in report.facts.windows.iter().enumerate() {
        let Some(graphics) = &window.graphics else {
            continue;
        };
        let size = window_size(window.width, window.height, window.scale);
        let bytes = size_label(graphics.bytes(None));
        lines.push(
            row(trf("Window {0} · {1}", &[&(index + 1), &size]), ui).child(value(
                bytes,
                VALUE_WIDTH,
                ui.foreground,
            )),
        );
        for line in memory_report::graphics_lines(graphics) {
            let detail = div()
                .text_color(ui.dim)
                .child(memory_report::graphics_detail(&line));
            let name = div()
                .pl_4()
                .flex()
                .gap_2()
                .child(memory_report::purpose_name(line.purpose))
                .child(detail);
            lines.push(row(name, ui).child(value(size_label(line.bytes), VALUE_WIDTH, ui.dim)));
        }
    }
    if total.shared > 0 {
        let shared = size_label(total.shared);
        lines.push(row(tr("Instance buffers of all windows"), ui).child(value(
            shared,
            VALUE_WIDTH,
            ui.foreground,
        )));
    }
    if let Some(device) = total.device {
        lines.push(
            row(tr("Metal in all, with the system's own"), ui).child(value(
                size_label(device),
                VALUE_WIDTH,
                ui.dim,
            )),
        );
    }
    let body = rows().children(lines).child(remark(
        tr(
            "While a window draws frame after frame — an animation, scrolling, an agent at work — the graphics driver holds working memory of its own on top of this, and gives it back a few seconds after the last frame.",
        ),
        ui,
    ));
    Some(Folded {
        part: Part::Graphics,
        title: tr("Window Graphics"),
        summary: size_label(total.total()),
        body,
    })
}

/// The programs Flux started, by who started them, with their processes.
fn programs(children: &[ChildGroup], ui: UiColors) -> Folded {
    let processes: usize = children.iter().map(|group| group.processes).sum();
    let bytes: u64 = children.iter().map(|group| group.bytes).sum();
    let lines = children.iter().map(|group| {
        let label = match group.kind {
            Some(_) => group.label.clone(),
            None => trf("Other: {0}", &[&group.label]),
        };
        let mark = icon(owner_icon(group.kind), ui.dim)
            .flex_none()
            .size(px(13.));
        let name = div()
            .flex()
            .items_center()
            .gap_2()
            .child(mark)
            .child(div().min_w_0().truncate().child(label));
        let count = trn(group.processes, "{n} process", "{n} processes");
        row(name, ui)
            .child(value(count, COUNT_WIDTH, ui.dim))
            .child(value(size_label(group.bytes), VALUE_WIDTH, ui.foreground))
    });
    let body = rows().children(lines).when(children.is_empty(), |body| {
        body.child(empty(tr("No programs are running."), ui))
    });
    Folded {
        part: Part::Programs,
        title: tr("Programs Flux started"),
        summary: match children.is_empty() {
            true => tr("None").to_string(),
            false => format!(
                "{} · {}",
                trn(processes, "{n} process", "{n} processes"),
                size_label(bytes)
            ),
        },
        body,
    }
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
fn plugins(plugins: &[PluginMemory], ui: UiColors) -> Folded {
    let bytes: usize = plugins
        .iter()
        .map(|plugin| plugin.memory + plugin.code)
        .sum();
    let none = plugins.is_empty();
    let mut sorted: Vec<&PluginMemory> = plugins.iter().collect();
    sorted.sort_by_key(|plugin| std::cmp::Reverse(plugin.memory));
    let lines = sorted.into_iter().map(|plugin| {
        let code = match plugin.code {
            0 => "—".to_string(),
            code => size_label(code as u64),
        };
        let memory = size_label(plugin.memory as u64);
        row(memory_report::plugin_label(plugin), ui)
            .child(value(memory, VALUE_WIDTH, ui.foreground))
            .child(value(size_label(plugin.peak as u64), VALUE_WIDTH, ui.dim))
            .child(value(code, VALUE_WIDTH, ui.dim))
    });
    let titles = [
        (tr("Memory"), VALUE_WIDTH),
        (tr("Peak"), VALUE_WIDTH),
        (tr("Code"), VALUE_WIDTH),
    ];
    let body = rows()
        .when(none, |body| {
            body.child(empty(tr("No plugins are running."), ui))
        })
        .when(!none, |body| body.child(columns(&titles, ui)))
        .children(lines);
    Folded {
        part: Part::Plugins,
        title: tr("Plugins"),
        summary: match none {
            true => tr("None").to_string(),
            false => size_label(bytes as u64),
        },
        body,
    }
}

/// The decoded pictures, by the cache that holds them.
fn pictures(images: &[ImageCacheFacts], ui: UiColors) -> Folded {
    let count: usize = images.iter().map(|cache| cache.images).sum();
    let bytes: u64 = images.iter().map(|cache| cache.bytes).sum();
    let lines = images.iter().map(|cache| {
        let pictures = trn(cache.images, "{n} picture", "{n} pictures");
        row(memory_report::image_cache_name(cache.cache), ui)
            .child(value(pictures, COUNT_WIDTH, ui.dim))
            .child(value(size_label(cache.bytes), VALUE_WIDTH, ui.foreground))
    });
    let body = rows().children(lines).when(images.is_empty(), |body| {
        body.child(empty(tr("No pictures are held decoded."), ui))
    });
    Folded {
        part: Part::Pictures,
        title: tr("Decoded Pictures"),
        summary: match images.is_empty() {
            true => tr("None").to_string(),
            false => format!(
                "{} · {}",
                trn(count, "{n} picture", "{n} pictures"),
                size_label(bytes)
            ),
        },
        body,
    }
}

/// The grammars' stores (an estimate of their memory) and, by language, the tabs and their trees.
fn grammars(stores: usize, grammars: &[GrammarLine], ui: UiColors) -> Folded {
    let lines = grammars.iter().map(|line| {
        row(line.name.clone(), ui)
            .child(value(line.tabs.to_string(), VALUE_WIDTH, ui.foreground))
            .child(value(line.nodes.to_string(), COUNT_WIDTH, ui.foreground))
            .child(value(line.stores.to_string(), VALUE_WIDTH, ui.foreground))
    });
    let titles = [
        (tr("Tabs"), VALUE_WIDTH),
        (tr("Tree nodes"), COUNT_WIDTH),
        (tr("Stores"), VALUE_WIDTH),
    ];
    let body = rows()
        .when(grammars.is_empty(), |body| {
            body.child(empty(tr("No files with a grammar are open."), ui))
        })
        .when(!grammars.is_empty(), |body| body.child(columns(&titles, ui)))
        .children(lines)
        .child(remark(
            tr(
                "A store is a grammar's working memory: each tab has its own, an embedded language adds one. Its size is an estimate.",
            ),
            ui,
        ));
    let size = size_label(stores as u64 * flux_syntax::STORE_ESTIMATE);
    Folded {
        part: Part::Grammars,
        title: tr("Grammars"),
        summary: match stores {
            0 => tr("None").to_string(),
            _ => trf(
                "{0}, about {1}",
                &[&trn(stores, "{n} store", "{n} stores"), &size],
            ),
        },
        body,
    }
}

/// The windows with their sizes and scale, the screens, and how long Flux has been running.
fn windows(report: &MemoryReport, ui: UiColors) -> Folded {
    let facts = &report.facts;
    let line = |label: &'static str, text: String| {
        row(label, ui).child(
            div()
                .flex_none()
                .max_w(gpui::relative(0.7))
                .text_color(ui.foreground)
                .child(text),
        )
    };
    let mut lines = Vec::new();
    for window in &facts.windows {
        lines.push(line(
            tr("Window"),
            window_size(window.width, window.height, window.scale),
        ));
    }
    for (width, height) in &facts.screens {
        let size = trf(
            "{0}×{1} pt",
            &[&format!("{width:.0}"), &format!("{height:.0}")],
        );
        lines.push(line(tr("Screen"), size));
    }
    if let Some(uptime) = report.uptime {
        let uptime = crate::agents::transcript::format_duration(uptime);
        lines.push(line(tr("Uptime"), uptime));
    }
    Folded {
        part: Part::Windows,
        title: tr("Windows and Uptime"),
        summary: trn(facts.windows.len(), "{n} window", "{n} windows"),
        body: rows().children(lines),
    }
}

fn window_size(width: f32, height: f32, scale: f32) -> String {
    trf(
        "{0}×{1} pt, scale {2}",
        &[&format!("{width:.0}"), &format!("{height:.0}"), &scale],
    )
}
