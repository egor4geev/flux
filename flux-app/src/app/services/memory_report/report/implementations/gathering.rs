use std::collections::HashMap;
use std::time::{Duration, Instant};

use flux_platform::memory;
use flux_platform::process::ProcessEntry;
use flux_syntax::grammar_stores;
use gpui::{App, AppContext, Task};

use crate::app::services::memory_report::plugins::plugin_label;
use crate::app::services::memory_report::report::{
    AppFacts, ChildGroup, GrammarLine, HeapFacts, MemoryReport, Owner, OwnerKind, TreeFacts,
    WindowFacts,
};
use crate::i18n::trf;
use crate::workspace::Workspace;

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
        images: super::image_caches::collect(cx),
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
                .filter_map(|editor| editor.read(cx).tree_facts())
                .map(|(language, nodes)| TreeFacts { language, nodes }),
        );
        // A window being updated (the report asked from inside it) can't be read: left out.
        if let Ok(window) = handle.update(cx, |_, window, _| {
            let size = window.viewport_size();
            WindowFacts {
                width: f32::from(size.width),
                height: f32::from(size.height),
                scale: window.scale_factor(),
                graphics: window.graphics_memory(),
            }
        }) {
            facts.windows.push(window);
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
            let agent = crate::base::agent_registry::display_name(session.agent_id().as_str(), cx);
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
                pid: view.shell_pid(),
            });
        }
    }
    for (name, pid) in workspace.run_programs(cx) {
        owners.push(Owner {
            kind: OwnerKind::Terminal,
            label: trf("Run · {0}", &[&name]),
            pid,
        });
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
    let grammars = grammar_lines(&facts.trees, &stores, |language| {
        flux_syntax::language_by_name(language).map_or_else(
            || language.to_string(),
            |found| found.display_name().to_string(),
        )
    });
    let heap = memory::heap_in_use().map(|in_use| HeapFacts {
        in_use,
        syntax_trees: flux_syntax::tree_sitter_memory(),
    });
    MemoryReport {
        uptime: uptime(),
        process,
        heap,
        children,
        plugins,
        stores: stores.len(),
        grammars,
        facts,
        took: started.elapsed(),
    }
}

#[cfg(any(target_os = "macos", windows))]
pub(in crate::app::services::memory_report::report) fn descendants(
    list: &[ProcessEntry],
    me: u32,
) -> Vec<u32> {
    flux_platform::process::descendants(list, me, flux_platform::process::started)
}

#[cfg(not(any(target_os = "macos", windows)))]
fn descendants(_: &[ProcessEntry], _: u32) -> Vec<u32> {
    Vec::new()
}

/// How long Flux has been running.
pub(in crate::app::services::memory_report::report) fn uptime() -> Option<Duration> {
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

/// Each of Flux's descendants goes to the owner of the nearest process up its line that has
/// one (a terminal's `cargo` to the terminal); the rest to the program Flux started them from.
/// Their memory is summed; a process that ended meanwhile counts as a process with none.
pub(in crate::app::services::memory_report::report) fn attribute(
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

/// The languages of the tabs and of the stores, with their counts and their names for people
/// (`name_of`), in the order of those names.
pub(in crate::app::services::memory_report::report) fn grammar_lines(
    trees: &[TreeFacts],
    stores: &[flux_syntax::GrammarStore],
    name_of: impl Fn(&str) -> String,
) -> Vec<GrammarLine> {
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
        line(&mut lines, &store.language).stores += 1;
    }
    for line in &mut lines {
        line.name = name_of(&line.language);
    }
    lines.sort_by_key(|line| line.name.to_lowercase());
    lines
}
