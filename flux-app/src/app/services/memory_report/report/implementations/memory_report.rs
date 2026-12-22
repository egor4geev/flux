use flux_plugin::memory::PluginMemory;

use crate::app::services::memory_report::plugins::{code_label, plugin_label};
#[cfg(test)]
use crate::app::services::memory_report::report::attribute;
use crate::app::services::memory_report::report::{
    MemoryReport, WindowGraphics, graphics_detail, graphics_lines, image_cache_name, kind_name,
    megabytes, purpose_name,
};
use crate::i18n::{tr, trf, trn};

impl MemoryReport {
    /// What the windows' renderers hold; `None` when no window could tell.
    pub fn window_graphics(&self) -> Option<WindowGraphics> {
        let mut graphics = self
            .facts
            .windows
            .iter()
            .filter_map(|window| window.graphics.as_ref())
            .peekable();
        let first = graphics.peek().copied()?;
        let shared = first.shared.iter().map(|texture| texture.bytes).sum();
        let device = first.device_allocated;
        Some(WindowGraphics {
            windows: graphics.map(|graphics| graphics.bytes(None)).sum(),
            shared,
            device,
        })
    }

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
        let machine = crate::app::feedback::machine();
        lines.push(format!("Flux {}", machine.version));
        lines.extend(
            [machine.macos, machine.hardware]
                .into_iter()
                .filter(|line| !line.is_empty()),
        );
        if let Some(uptime) = self.uptime {
            lines.push(trf(
                "Uptime: {0}",
                &[&crate::agents::transcript::format_duration(uptime)],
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
        if self.window_graphics().is_some() {
            lines.push(String::new());
            self.graphics_lines(&mut lines);
        }
        if self.heap.is_some() {
            lines.push(String::new());
            self.heap_lines(&mut lines);
        }
        lines.push(String::new());
        self.children_lines(&mut lines);
        lines.push(String::new());
        self.plugin_lines(&mut lines);
        lines.push(String::new());
        self.image_lines(&mut lines);
        lines.push(String::new());
        self.grammar_lines(&mut lines);
        lines.push(String::new());
        lines.push(trf(
            "Collected in {0}",
            &[&crate::agents::transcript::format_duration(self.took)],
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

    /// Each window's frames, path textures and atlases; the buffers they share; what Metal has
    /// allocated in all.
    fn graphics_lines(&self, lines: &mut Vec<String>) {
        let Some(total) = self.window_graphics() else {
            return;
        };
        lines.push(trf("Window graphics: {0}", &[&megabytes(total.total())]));
        for (index, window) in self.facts.windows.iter().enumerate() {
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
            lines.push(format!(
                "    {}",
                trf(
                    "Window {0} — {1}: {2}",
                    &[&(index + 1), &size, &megabytes(graphics.bytes(None))]
                )
            ));
            for line in graphics_lines(graphics) {
                lines.push(format!(
                    "        {}: {} ({})",
                    purpose_name(line.purpose),
                    megabytes(line.bytes),
                    graphics_detail(&line)
                ));
            }
        }
        if total.shared > 0 {
            lines.push(format!(
                "    {}",
                trf(
                    "Instance buffers of all windows: {0}",
                    &[&megabytes(total.shared)]
                )
            ));
        }
        if let Some(device) = total.device {
            lines.push(format!(
                "    {}",
                trf(
                    "Metal has allocated in all: {0} (with the system's own)",
                    &[&megabytes(device)]
                )
            ));
        }
    }

    /// The heap's data: the holders counted, the rest.
    fn heap_lines(&self, lines: &mut Vec<String>) {
        let Some(heap) = &self.heap else {
            return;
        };
        lines.push(trf("Heap in use: {0}", &[&megabytes(heap.in_use)]));
        for (name, bytes) in self.heap_holders() {
            lines.push(format!("    {name}: {}", megabytes(bytes)));
        }
    }

    /// What holds the heap's data, the counted holders first, the rest last (none when nothing
    /// is counted).
    pub fn heap_holders(&self) -> Vec<(&'static str, u64)> {
        let Some(heap) = &self.heap else {
            return Vec::new();
        };
        let mut holders = Vec::new();
        if let Some(trees) = heap.syntax_trees {
            holders.push((tr("Syntax trees (tree-sitter)"), trees));
        }
        let pictures: u64 = self.facts.images.iter().map(|cache| cache.bytes).sum();
        if pictures > 0 {
            holders.push((tr("Decoded pictures"), pictures));
        }
        if !holders.is_empty() {
            let counted: u64 = holders.iter().map(|(_, bytes)| bytes).sum();
            holders.push((tr("The rest"), heap.in_use.saturating_sub(counted)));
        }
        holders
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

    /// The decoded pictures, by cache.
    fn image_lines(&self, lines: &mut Vec<String>) {
        let images: usize = self.facts.images.iter().map(|cache| cache.images).sum();
        let bytes: u64 = self.facts.images.iter().map(|cache| cache.bytes).sum();
        lines.push(trf(
            "Decoded pictures: {0}, {1}",
            &[&images, &megabytes(bytes)],
        ));
        for cache in &self.facts.images {
            lines.push(format!(
                "    {}: {} ({})",
                image_cache_name(cache.cache),
                megabytes(cache.bytes),
                trn(cache.images, "{n} picture", "{n} pictures"),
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
                    "{0}: tabs {1}, tree nodes {2}, stores {3}",
                    &[&line.name, &line.tabs, &line.nodes, &line.stores],
                )
            ));
        }
    }
}

impl MemoryReport {
    pub(super) fn plugin_lines(&self, lines: &mut Vec<String>) {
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
                        &code_label(plugin.code),
                    ],
                )
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::services::memory_report::report::{
        AppFacts, ChildGroup, GrammarLine, HeapFacts, Owner, OwnerKind, TreeFacts, WindowFacts,
        grammar_lines,
    };
    use crate::media::image_memory::{ImageCache, ImageCacheFacts};
    use flux_platform::memory::{MemoryKind, ProcessMemory};
    use flux_platform::process::ProcessEntry;
    use flux_plugin::memory::PluginMemory;
    use flux_plugin::runtime::InstanceRole;
    use gpui::{GraphicsMemory, GraphicsPurpose};
    use std::time::Duration;

    fn entry(pid: u32, parent: u32, name: &str) -> ProcessEntry {
        ProcessEntry {
            pid,
            parent,
            name: name.to_string(),
        }
    }

    fn texture(
        purpose: GraphicsPurpose,
        width: u32,
        height: u32,
        bytes: u64,
    ) -> gpui::GraphicsTexture {
        gpui::GraphicsTexture {
            purpose,
            width,
            height,
            bytes,
        }
    }

    /// The windows' own textures add up, the shared buffers count once, and Metal's total is
    /// the first window's.
    #[test]
    fn window_graphics_add_up() {
        let window = |frame: u64| WindowFacts {
            graphics: Some(GraphicsMemory {
                textures: vec![texture(GraphicsPurpose::Frame, 100, 100, frame)],
                shared: vec![texture(GraphicsPurpose::InstanceBuffer, 0, 0, 7)],
                frames_presented: 0,
                device_allocated: Some(1000),
            }),
            ..WindowFacts::default()
        };
        let report = MemoryReport {
            facts: AppFacts {
                windows: vec![window(10), window(20), WindowFacts::default()],
                ..AppFacts::default()
            },
            ..MemoryReport::default()
        };
        assert_eq!(
            report.window_graphics(),
            Some(WindowGraphics {
                windows: 30,
                shared: 7,
                device: Some(1000),
            })
        );
        assert_eq!(MemoryReport::default().window_graphics(), None);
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
                language: "rust".into(),
                busy: false,
            },
            flux_syntax::GrammarStore {
                language: "rust".into(),
                busy: true,
            },
            flux_syntax::GrammarStore {
                language: "toml".into(),
                busy: false,
            },
        ];
        let lines = grammar_lines(&trees, &stores, |language| match language {
            "rust" => "Rust".into(),
            "markdown" => "Markdown".into(),
            other => other.into(),
        });
        let rust = lines.iter().find(|line| line.language == "rust").unwrap();
        assert_eq!((rust.tabs, rust.nodes, rust.stores), (2, 150, 2));
        let toml = lines.iter().find(|line| line.language == "toml").unwrap();
        assert_eq!((toml.tabs, toml.stores), (0, 1));
        // In the order of the names people read, an unknown language by its key.
        assert_eq!(
            lines
                .iter()
                .map(|line| line.name.as_str())
                .collect::<Vec<_>>(),
            ["Markdown", "Rust", "toml"]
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
                    graphics: Some(GraphicsMemory {
                        textures: vec![
                            texture(GraphicsPurpose::Frame, 3024, 1890, 23 << 20),
                            texture(GraphicsPurpose::Frame, 3024, 1890, 23 << 20),
                            texture(GraphicsPurpose::PathAtlas, 512, 256, 1 << 19),
                            texture(GraphicsPurpose::PathAtlasMultisample, 512, 256, 0),
                            texture(GraphicsPurpose::MonochromeAtlas, 1024, 1024, 1 << 20),
                            texture(GraphicsPurpose::MonochromeAtlas, 2048, 1024, 2 << 20),
                        ],
                        shared: vec![texture(GraphicsPurpose::InstanceBuffer, 0, 0, 2 << 20)],
                        frames_presented: 10,
                        device_allocated: Some(60 << 20),
                    }),
                }],
                screens: vec![(1512., 982.)],
                images: vec![ImageCacheFacts {
                    cache: ImageCache::PluginPictures,
                    images: 3,
                    bytes: 5 << 20,
                }],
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
                name: "Rust".into(),
                stores: 2,
                tabs: 2,
                nodes: 1234,
            }],
            heap: Some(HeapFacts {
                in_use: 300 << 20,
                syntax_trees: Some(120 << 20),
            }),
            took: Duration::from_millis(12),
        };
        let text = report.to_text();
        assert!(
            !text.contains("multisampled"),
            "a memoryless texture is left out:\n{text}"
        );
        for expected in [
            "Flux memory report",
            "Uptime: 3 h 2 min",
            "Open windows: 1 — 1512×945 pt, scale 2",
            "Screens: 1512×982",
            "Memory: 1000.0 MB (peak 1200.0 MB)",
            "Window graphics: 51.5 MB",
            "    Window 1 — 1512×945 pt, scale 2: 49.5 MB",
            "        Frames: 46.0 MB (2 × 3024×1890)",
            "        Paths: 0.5 MB (1 × 512×256)",
            "        Glyphs and icons: 3.0 MB (2 textures)",
            "    Instance buffers of all windows: 2.0 MB",
            "    Metal has allocated in all: 60.0 MB (with the system's own)",
            "Decoded pictures: 3, 5.0 MB",
            "    Plugins' pictures (avatars, photos): 5.0 MB (3 pictures)",
            "    Graphics buffers: 600.0 MB",
            "    Heap: 375.0 MB",
            "    Other: 25.0 MB",
            "Programs Flux started: 2 processes, 3.0 MB",
            "    Other: git: 3.0 MB (2 processes)",
            "Plugins: 1, memory 2.0 MB, code 1.0 MB",
            "    TODO (service): memory 2.0 MB, peak 3.0 MB, code 1.0 MB",
            "Heap in use: 300.0 MB",
            "    Syntax trees (tree-sitter): 120.0 MB",
            "    Decoded pictures: 5.0 MB",
            "    The rest: 175.0 MB",
            "Grammar stores: 2, about 2.2 MB (estimate)",
            "    Rust: tabs 2, tree nodes 1234, stores 2",
            "Collected in 12 ms",
        ] {
            assert!(text.contains(expected), "{expected:?} not in:\n{text}");
        }
    }
}
