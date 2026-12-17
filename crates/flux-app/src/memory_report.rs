//! The memory report (release 0.9.0): how much memory Flux takes, what it is made of, and who
//! holds it — the programs Flux started, the plugins, the grammars. Testers send it instead of
//! guesses; it measures the memory work of 0.9.0.
//!
//! Two steps, so that the UI thread only reads what it has at hand: [`app_facts`] on the UI thread
//! (the windows, the processes Flux knows the owners of, the tabs' trees), then [`build`] on a
//! background thread (the system's calls: the process's memory and its regions, the process list,
//! each child's memory). [`report`] does both. Nothing runs while nobody asks.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use flux_platform::memory::{self, MemoryKind, ProcessMemory};
use flux_platform::process::ProcessEntry;
use flux_plugin::memory::PluginMemory;
use flux_plugin::runtime::InstanceRole;
use flux_syntax::{StoreKind, grammar_stores};
use gpui::{App, AppContext, Task};

use crate::i18n::{tr, trf, trn};
use crate::workspace::Workspace;

/// Who started a child process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OwnerKind {
    Agent,
    Terminal,
    LanguageServer,
    Plugin,
}

/// A process Flux started for someone: the root of what is counted for them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner {
    pub kind: OwnerKind,
    /// "Claude · Fix the parser", "Terminal · zsh", "Language server · rust-analyzer".
    pub label: String,
    pub pid: u32,
}

/// A window: its size in points and its scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowFacts {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
}

/// A tab's syntax tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeFacts {
    pub language: String,
    pub nodes: usize,
}

/// What the app knows about itself: read on the UI thread, cheap.
#[derive(Debug, Clone, Default)]
pub struct AppFacts {
    pub windows: Vec<WindowFacts>,
    /// The screens' sizes in points.
    pub screens: Vec<(f32, f32)>,
    pub owners: Vec<Owner>,
    pub trees: Vec<TreeFacts>,
}

/// The processes of one owner (or of nobody known: `kind` is `None`, the label is the program).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildGroup {
    pub kind: Option<OwnerKind>,
    pub label: String,
    pub processes: usize,
    pub bytes: u64,
}

/// One language's grammar stores and trees.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GrammarLine {
    pub language: String,
    /// Stores of tabs' parsers.
    pub documents: usize,
    /// Stores of layers' parsers that hold the language (one store may hold several).
    pub layers: usize,
    /// Tabs of the language, and their trees' nodes.
    pub tabs: usize,
    pub nodes: usize,
}

/// The whole report.
#[derive(Debug, Clone, Default)]
pub struct MemoryReport {
    pub facts: AppFacts,
    pub uptime: Option<Duration>,
    /// `None` on a system Flux doesn't count memory on.
    pub process: Option<ProcessMemory>,
    /// The largest first; the programs nobody known started last.
    pub children: Vec<ChildGroup>,
    pub plugins: Vec<PluginMemory>,
    /// Every live store of the grammars (a layers' store holding several languages counts once).
    pub stores: usize,
    pub grammars: Vec<GrammarLine>,
    /// How long [`build`] took.
    pub took: Duration,
}

/// The report: the facts now, the rest on a background thread.
pub fn report(cx: &mut App) -> Task<MemoryReport> {
    let facts = app_facts(cx);
    cx.background_spawn(async move { build(facts) })
}

/// What the windows know: their sizes, the processes they started, their tabs' trees.
pub fn app_facts(cx: &mut App) -> AppFacts {
    let mut facts = AppFacts {
        screens: cx
            .displays()
            .iter()
            .map(|display| {
                let size = display.bounds().size;
                (f32::from(size.width), f32::from(size.height))
            })
            .collect(),
        ..AppFacts::default()
    };
    for handle in cx.windows() {
        let Some(window) = handle.downcast::<Workspace>() else {
            continue;
        };
        let Ok(workspace) = window.read(cx) else {
            continue;
        };
        facts.owners.extend(workspace_owners(workspace, cx));
        facts.trees.extend(
            workspace
                .editors(cx)
                .iter()
                .filter_map(|editor| editor.read(cx).highlighter.tree_facts())
                .map(|(language, nodes)| TreeFacts { language, nodes }),
        );
        // A window being updated (the report asked from inside it) can't be read: left out.
        if let Ok(size) = handle.update(cx, |_, window, _| {
            let size = window.viewport_size();
            WindowFacts {
                width: f32::from(size.width),
                height: f32::from(size.height),
                scale: window.scale_factor(),
            }
        }) {
            facts.windows.push(size);
        }
    }
    let mut seen = Vec::new();
    facts.owners.retain(|owner| {
        let new = !seen.contains(&owner.pid);
        seen.push(owner.pid);
        new
    });
    facts
}

/// The processes a window started: its agents' sessions, terminals and language servers.
fn workspace_owners(workspace: &Workspace, cx: &App) -> Vec<Owner> {
    let mut owners = Vec::new();
    for session in workspace.claude.read(cx).sessions() {
        let session = session.read(cx);
        if let Some(pid) = session.pid() {
            let agent = crate::agent_registry::display_name(session.agent_id().as_str(), cx);
            owners.push(Owner {
                kind: OwnerKind::Agent,
                label: format!("{agent} · {}", session.title()),
                pid,
            });
        }
    }
    for group in workspace.terminal_groups(cx) {
        for view in group.read(cx).views() {
            let view = view.read(cx);
            owners.push(Owner {
                kind: OwnerKind::Terminal,
                label: trf("Terminal · {0}", &[&view.label()]),
                pid: view.terminal.shell_pid(),
            });
        }
    }
    for server in workspace.lsp.read(cx).running_servers() {
        if let Some(pid) = server.pid() {
            owners.push(Owner {
                kind: OwnerKind::LanguageServer,
                label: trf("Language server · {0}", &[&server.name()]),
                pid,
            });
        }
    }
    owners
}

/// The system's part of the report: the process, its children, the plugins, the grammars.
pub fn build(facts: AppFacts) -> MemoryReport {
    let started = Instant::now();
    let process = memory::this_process();
    let plugins = flux_plugin::memory::snapshot();
    let list = flux_platform::process::list();
    let me = std::process::id();
    let descendants = descendants(&list, me);
    let mut owners = facts.owners.clone();
    for plugin in &plugins {
        for &pid in &plugin.pids {
            let program = list
                .iter()
                .find(|entry| entry.pid == pid)
                .map_or_else(|| pid.to_string(), |entry| entry.name.clone());
            owners.push(Owner {
                kind: OwnerKind::Plugin,
                label: format!("{} · {program}", plugin_label(plugin)),
                pid,
            });
        }
    }
    let children = attribute(&list, &descendants, &owners, memory::of_pid);
    let stores = grammar_stores();
    let grammars = grammar_lines(&facts.trees, &stores);
    MemoryReport {
        uptime: uptime(),
        process,
        children,
        plugins,
        stores: stores.len(),
        grammars,
        facts,
        took: started.elapsed(),
    }
}

#[cfg(any(target_os = "macos", windows))]
fn descendants(list: &[ProcessEntry], me: u32) -> Vec<u32> {
    flux_platform::process::descendants(list, me, flux_platform::process::started)
}

#[cfg(not(any(target_os = "macos", windows)))]
fn descendants(_: &[ProcessEntry], _: u32) -> Vec<u32> {
    Vec::new()
}

/// How long Flux has been running.
fn uptime() -> Option<Duration> {
    #[cfg(any(target_os = "macos", windows))]
    {
        use std::time::{SystemTime, UNIX_EPOCH};
        let started = flux_platform::process::started(std::process::id())?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
        // macOS counts microseconds since 1970; Windows 100 ns ticks since 1601.
        let started = if cfg!(windows) {
            Duration::from_micros(started / 10).checked_sub(Duration::from_secs(11_644_473_600))?
        } else {
            Duration::from_micros(started)
        };
        now.checked_sub(started)
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    None
}

/// "FluxGram", "FluxGram (service)".
pub fn plugin_label(plugin: &PluginMemory) -> String {
    match plugin.role {
        InstanceRole::Window(_) => plugin.name.clone(),
        InstanceRole::Service => trf("{0} (service)", &[&plugin.name]),
    }
}

/// Each of Flux's descendants goes to the owner of the nearest process up its line that has
/// one (a terminal's `cargo` to the terminal); the rest to the program Flux started them from.
/// Their memory is summed; a process that ended meanwhile counts as a process with none.
fn attribute(
    list: &[ProcessEntry],
    descendants: &[u32],
    owners: &[Owner],
    memory_of: impl Fn(u32) -> Option<u64>,
) -> Vec<ChildGroup> {
    let parent_of: HashMap<u32, u32> = list.iter().map(|entry| (entry.pid, entry.parent)).collect();
    let name_of = |pid: u32| {
        list.iter()
            .find(|entry| entry.pid == pid)
            .map_or_else(|| pid.to_string(), |entry| entry.name.clone())
    };
    let mut groups: Vec<ChildGroup> = Vec::new();
    for &pid in descendants {
        let mut current = pid;
        let group = loop {
            if let Some(owner) = owners.iter().find(|owner| owner.pid == current) {
                break (Some(owner.kind), owner.label.clone());
            }
            match parent_of.get(&current) {
                Some(parent) if descendants.contains(parent) => current = *parent,
                // `current` is Flux's own child: nobody known started it.
                _ => break (None, name_of(current)),
            }
        };
        let bytes = memory_of(pid).unwrap_or(0);
        match groups
            .iter_mut()
            .find(|known| (known.kind, &known.label) == (group.0, &group.1))
        {
            Some(known) => {
                known.processes += 1;
                known.bytes += bytes;
            }
            None => groups.push(ChildGroup {
                kind: group.0,
                label: group.1,
                processes: 1,
                bytes,
            }),
        }
    }
    groups.sort_by(|a, b| {
        a.kind
            .is_none()
            .cmp(&b.kind.is_none())
            .then(b.bytes.cmp(&a.bytes))
    });
    groups
}

/// The languages of the tabs and of the stores, with their counts, in the order of their name.
fn grammar_lines(trees: &[TreeFacts], stores: &[flux_syntax::GrammarStore]) -> Vec<GrammarLine> {
    let mut lines: Vec<GrammarLine> = Vec::new();
    fn line<'a>(lines: &'a mut Vec<GrammarLine>, language: &str) -> &'a mut GrammarLine {
        let index = match lines.iter().position(|line| line.language == language) {
            Some(index) => index,
            None => {
                lines.push(GrammarLine {
                    language: language.to_string(),
                    ..GrammarLine::default()
                });
                lines.len() - 1
            }
        };
        &mut lines[index]
    }
    for tree in trees {
        let line = line(&mut lines, &tree.language);
        line.tabs += 1;
        line.nodes += tree.nodes;
    }
    for store in stores {
        for language in &store.languages {
            let line = line(&mut lines, language);
            match store.kind {
                StoreKind::Document => line.documents += 1,
                StoreKind::Layers => line.layers += 1,
            }
        }
    }
    lines.sort_by(|a, b| a.language.cmp(&b.language));
    lines
}

/// "12.3 MB": megabytes as the system's monitor counts them (1 MB = 1024 KB).
fn megabytes(bytes: u64) -> String {
    trf(
        "{0} MB",
        &[&format!("{:.1}", bytes as f64 / (1024. * 1024.))],
    )
}

/// The name of a part of the memory, as the report shows it.
pub fn kind_name(kind: MemoryKind) -> &'static str {
    match kind {
        MemoryKind::Heap => tr("Heap"),
        MemoryKind::Graphics => tr("Graphics buffers"),
        MemoryKind::GraphicsUnmapped => tr("Graphics in video memory"),
        MemoryKind::Anonymous => tr("Unlabeled memory (plugins, compiled code)"),
        MemoryKind::Stacks => tr("Thread stacks"),
        MemoryKind::Code => tr("Changed pages of code and libraries"),
        MemoryKind::Other => tr("Other"),
    }
}

impl MemoryReport {
    /// What the programs Flux started take, all together.
    pub fn children_total(&self) -> u64 {
        self.children.iter().map(|group| group.bytes).sum()
    }

    /// Flux with the programs it started: what closing it would give back. `None` when Flux's own
    /// memory isn't known.
    pub fn with_programs(&self) -> Option<u64> {
        Some(self.process.as_ref()?.total + self.children_total())
    }

    /// The report as text, for Copy and Save: the facts about this Flux and this computer, then
    /// the sections.
    pub fn to_text(&self) -> String {
        let mut lines = vec![tr("Flux memory report").to_string()];
        let machine = crate::feedback::machine();
        lines.push(format!("Flux {}", machine.version));
        lines.extend(
            [machine.macos, machine.hardware]
                .into_iter()
                .filter(|line| !line.is_empty()),
        );
        if let Some(uptime) = self.uptime {
            lines.push(trf(
                "Uptime: {0}",
                &[&crate::claude_transcript::format_duration(uptime)],
            ));
        }
        lines.push(trf("Open windows: {0}", &[&self.window_list()]));
        let screens: Vec<String> = self
            .facts
            .screens
            .iter()
            .map(|(width, height)| format!("{width:.0}×{height:.0}"))
            .collect();
        lines.push(trf("Screens: {0}", &[&screens.join(", ")]));
        lines.push(String::new());
        self.process_lines(&mut lines);
        lines.push(String::new());
        self.children_lines(&mut lines);
        lines.push(String::new());
        self.plugin_lines(&mut lines);
        lines.push(String::new());
        self.grammar_lines(&mut lines);
        lines.push(String::new());
        lines.push(trf(
            "Collected in {0}",
            &[&crate::claude_transcript::format_duration(self.took)],
        ));
        lines.join("\n")
    }

    /// "2 — 1512×945 pt, scale 2; 800×600 pt, scale 2".
    fn window_list(&self) -> String {
        let windows: Vec<String> = self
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
        match windows.is_empty() {
            true => "0".to_string(),
            false => format!("{} — {}", windows.len(), windows.join("; ")),
        }
    }

    fn process_lines(&self, lines: &mut Vec<String>) {
        let Some(process) = &self.process else {
            lines.push(trf("Memory: {0}", &[&tr("not available on this system")]));
            return;
        };
        let mut total = trf("Memory: {0}", &[&megabytes(process.total)]);
        if let Some(peak) = process.peak {
            total.push_str(&format!(" ({})", trf("peak {0}", &[&megabytes(peak)])));
        }
        lines.push(total);
        if let Some(committed) = process.committed {
            lines.push(trf("Committed memory: {0}", &[&megabytes(committed)]));
        }
        if let Some(video) = process.video {
            lines.push(trf("Video memory: {0}", &[&megabytes(video)]));
        }
        if process.parts_of != process.total {
            lines.push(tr("Committed memory consists of:").to_string());
        }
        for (kind, bytes) in &process.parts {
            lines.push(format!("    {}: {}", kind_name(*kind), megabytes(*bytes)));
        }
        if process.excess > 0 {
            lines.push(format!(
                "    {}",
                trf(
                    "The parts exceed the total by {0}",
                    &[&megabytes(process.excess)]
                )
            ));
        }
    }

    fn children_lines(&self, lines: &mut Vec<String>) {
        let processes: usize = self.children.iter().map(|group| group.processes).sum();
        let bytes = self.children_total();
        lines.push(trf(
            "Programs Flux started: {0}, {1}",
            &[
                &trn(processes, "{n} process", "{n} processes"),
                &megabytes(bytes),
            ],
        ));
        for group in &self.children {
            let label = match group.kind {
                Some(_) => group.label.clone(),
                None => trf("Other: {0}", &[&group.label]),
            };
            lines.push(format!(
                "    {label}: {} ({})",
                megabytes(group.bytes),
                trn(group.processes, "{n} process", "{n} processes")
            ));
        }
    }

    fn plugin_lines(&self, lines: &mut Vec<String>) {
        let memory: usize = self.plugins.iter().map(|plugin| plugin.memory).sum();
        let code: usize = self.plugins.iter().map(|plugin| plugin.code).sum();
        lines.push(trf(
            "Plugins: {0}, memory {1}, code {2}",
            &[
                &self.plugins.len(),
                &megabytes(memory as u64),
                &megabytes(code as u64),
            ],
        ));
        let mut plugins: Vec<&PluginMemory> = self.plugins.iter().collect();
        plugins.sort_by_key(|plugin| std::cmp::Reverse(plugin.memory));
        for plugin in plugins {
            lines.push(format!(
                "    {}",
                trf(
                    "{0}: memory {1}, peak {2}, code {3}",
                    &[
                        &plugin_label(plugin),
                        &megabytes(plugin.memory as u64),
                        &megabytes(plugin.peak as u64),
                        &megabytes(plugin.code as u64),
                    ],
                )
            ));
        }
    }

    fn grammar_lines(&self, lines: &mut Vec<String>) {
        lines.push(trf(
            "Grammar stores: {0}, about {1} (estimate)",
            &[
                &self.stores,
                &megabytes(self.stores as u64 * flux_syntax::STORE_ESTIMATE),
            ],
        ));
        for line in &self.grammars {
            lines.push(format!(
                "    {}",
                trf(
                    "{0}: tabs {1}, tree nodes {2}, stores of tabs {3}, stores of layers {4}",
                    &[
                        &line.language,
                        &line.tabs,
                        &line.nodes,
                        &line.documents,
                        &line.layers,
                    ],
                )
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(pid: u32, parent: u32, name: &str) -> ProcessEntry {
        ProcessEntry {
            pid,
            parent,
            name: name.to_string(),
        }
    }

    fn owner(kind: OwnerKind, label: &str, pid: u32) -> Owner {
        Owner {
            kind,
            label: label.to_string(),
            pid,
        }
    }

    /// A terminal's commands go to the terminal, an agent's tools to the agent; what nobody known
    /// started goes to its program, last.
    #[test]
    fn children_go_to_their_owners() {
        let list = [
            entry(1, 0, "launchd"),
            entry(10, 1, "flux"),
            entry(20, 10, "zsh"),
            entry(21, 20, "cargo"),
            entry(22, 21, "rustc"),
            entry(30, 10, "claude"),
            entry(31, 30, "node"),
            entry(40, 10, "git"),
            entry(41, 10, "git"),
            entry(50, 10, "rust-analyzer"),
        ];
        let descendants = [20, 21, 22, 30, 31, 40, 41, 50];
        let owners = [
            owner(OwnerKind::Terminal, "Terminal · zsh", 20),
            owner(OwnerKind::Agent, "Claude · Fix", 30),
            owner(
                OwnerKind::LanguageServer,
                "Language server · rust-analyzer",
                50,
            ),
        ];
        let memory = |pid: u32| (pid != 41).then_some(u64::from(pid) * 1000);
        let groups = attribute(&list, &descendants, &owners, memory);
        let summary: Vec<(Option<OwnerKind>, &str, usize, u64)> = groups
            .iter()
            .map(|group| {
                (
                    group.kind,
                    group.label.as_str(),
                    group.processes,
                    group.bytes,
                )
            })
            .collect();
        assert_eq!(
            summary,
            [
                (Some(OwnerKind::Terminal), "Terminal · zsh", 3, 63_000),
                (Some(OwnerKind::Agent), "Claude · Fix", 2, 61_000),
                (
                    Some(OwnerKind::LanguageServer),
                    "Language server · rust-analyzer",
                    1,
                    50_000
                ),
                (None, "git", 2, 40_000),
            ]
        );
    }

    #[test]
    fn grammars_count_tabs_and_stores() {
        let trees = [
            TreeFacts {
                language: "rust".into(),
                nodes: 100,
            },
            TreeFacts {
                language: "rust".into(),
                nodes: 50,
            },
            TreeFacts {
                language: "markdown".into(),
                nodes: 10,
            },
        ];
        let stores = [
            flux_syntax::GrammarStore {
                kind: StoreKind::Document,
                languages: vec!["rust".into()],
            },
            flux_syntax::GrammarStore {
                kind: StoreKind::Layers,
                languages: vec!["rust".into(), "toml".into()],
            },
        ];
        let lines = grammar_lines(&trees, &stores);
        let rust = lines.iter().find(|line| line.language == "rust").unwrap();
        assert_eq!(
            (rust.tabs, rust.nodes, rust.documents, rust.layers),
            (2, 150, 1, 1)
        );
        let toml = lines.iter().find(|line| line.language == "toml").unwrap();
        assert_eq!((toml.tabs, toml.layers), (0, 1));
        assert_eq!(
            lines
                .iter()
                .map(|line| line.language.as_str())
                .collect::<Vec<_>>(),
            ["markdown", "rust", "toml"]
        );
    }

    #[test]
    fn flux_with_its_programs_adds_their_memory() {
        let group = |bytes: u64| ChildGroup {
            kind: None,
            label: "git".into(),
            processes: 1,
            bytes,
        };
        let mut report = MemoryReport {
            children: vec![group(3 << 20), group(5 << 20)],
            ..MemoryReport::default()
        };
        assert_eq!(report.children_total(), 8 << 20);
        assert_eq!(report.with_programs(), None);
        report.process = Some(ProcessMemory {
            total: 600 << 20,
            ..ProcessMemory::default()
        });
        assert_eq!(report.with_programs(), Some(608 << 20));
    }

    #[test]
    fn the_text_has_every_section() {
        let report = MemoryReport {
            facts: AppFacts {
                windows: vec![WindowFacts {
                    width: 1512.,
                    height: 945.,
                    scale: 2.,
                }],
                screens: vec![(1512., 982.)],
                ..AppFacts::default()
            },
            uptime: Some(Duration::from_secs(3 * 3600 + 120)),
            process: Some(ProcessMemory {
                total: 1000 << 20,
                peak: Some(1200 << 20),
                parts_of: 1000 << 20,
                parts: vec![
                    (MemoryKind::Graphics, 600 << 20),
                    (MemoryKind::Heap, 375 << 20),
                    (MemoryKind::Other, 25 << 20),
                ],
                ..ProcessMemory::default()
            }),
            children: vec![ChildGroup {
                kind: None,
                label: "git".into(),
                processes: 2,
                bytes: 3 << 20,
            }],
            plugins: vec![PluginMemory {
                id: "flux.todo".into(),
                name: "TODO".into(),
                role: InstanceRole::Service,
                memory: 2 << 20,
                peak: 3 << 20,
                code: 1 << 20,
                pids: Vec::new(),
            }],
            stores: 2,
            grammars: vec![GrammarLine {
                language: "rust".into(),
                documents: 2,
                layers: 0,
                tabs: 2,
                nodes: 1234,
            }],
            took: Duration::from_millis(12),
        };
        let text = report.to_text();
        for expected in [
            "Flux memory report",
            "Uptime: 3 h 2 min",
            "Open windows: 1 — 1512×945 pt, scale 2",
            "Screens: 1512×982",
            "Memory: 1000.0 MB (peak 1200.0 MB)",
            "    Graphics buffers: 600.0 MB",
            "    Heap: 375.0 MB",
            "    Other: 25.0 MB",
            "Programs Flux started: 2 processes, 3.0 MB",
            "    Other: git: 3.0 MB (2 processes)",
            "Plugins: 1, memory 2.0 MB, code 1.0 MB",
            "    TODO (service): memory 2.0 MB, peak 3.0 MB, code 1.0 MB",
            "Grammar stores: 2, about 2.2 MB (estimate)",
            "    rust: tabs 2, tree nodes 1234, stores of tabs 2, stores of layers 0",
            "Collected in 12 ms",
        ] {
            assert!(text.contains(expected), "{expected:?} not in:\n{text}");
        }
    }
}
