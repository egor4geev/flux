//! Settings → Plugins (stage 8, ADR-029), as Plugins in JetBrains IDEs: the installed plugins —
//! bundled, downloaded, under development — with their details (description, permissions, what
//! they add, the log), turning them on and off without a restart, removing them, and «Install
//! Plugin from Disk…» with a question about the plugin's permissions.
//!
//! The page is a list on the left (a search field, the plugins in groups, a switch on each) and
//! the selected plugin on the right: who made it, its buttons, and tabs — Overview, Permissions,
//! Contributions, Log. The gear menu installs a plugin from a folder (under development: Flux
//! builds it with cargo and reloads it when it changes) or an archive, and reloads the plugins
//! under development.
//!
//! Stage 8.3: two tabs at the top, as in JetBrains IDEs — Marketplace (the catalog,
//! [`crate::plugin_catalog`]) and Installed (the list above). An installed plugin the catalog has a
//! newer version of offers «Update to …», and the list says how many updates there are, with
//! «Update All»; the Contributions tab lists the languages, language servers, themes and icon sets
//! a plugin brings, and what of them couldn't be read. Flux Themes is part of Flux: it can't be
//! turned off (Flux needs a theme).

use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use flux_plugin::catalog::IndexEntry;
use flux_plugin::install::{Candidate, CandidateKind};
use flux_plugin::log::{Level, LogLine, PluginLog};
use flux_plugin::manifest::{
    FolderAccess, GrammarSourceSpec, InstallSpec, Manifest, MenuLocation, Permissions,
    ProjectAccess,
};
use flux_plugin::registry::{PluginEntry, PluginSource, ScanError};
use gpui::{
    AnyElement, App, AppContext as _, AsyncWindowContext, ClickEvent, Context, DismissEvent, Div,
    Entity, EventEmitter, FocusHandle, Focusable, FontWeight, Hsla, KeyBinding, Keystroke,
    MouseButton, MouseDownEvent, PathPromptOptions, Pixels, Point, Render, ScrollStrategy,
    SharedString, Subscription, UniformListScrollHandle, WeakEntity, Window, actions, div,
    prelude::*, px, svg, uniform_list,
};

use crate::app::feedback;
use crate::context_menu::ContextMenu;
use crate::dialog::Dialog;
use crate::frame::settings_view::{self, Section};
use crate::i18n::{lang_code, tr, trf, trn};
use crate::icons::{self, IconName, icon};
use crate::input::{InputEvent, TextInput};
use crate::plugin_catalog::{self, PluginCatalog};
use crate::plugins::{self, PluginStatus, PluginStore};
use crate::search::command_palette::keystroke_label;
use crate::settings;
use crate::theme::{self, Theme, UiColors};
use crate::ui;
use crate::workspace::{Workspace, tilde};

actions!(plugin_manager, [SelectNext, SelectPrevious]);

/// The list of plugins; the details take the rest of the page.
const LIST_WIDTH: f32 = 248.;
/// The plugin's icon in the list, and in the details.
const LIST_ICON: f32 = 18.;
const DETAILS_ICON: f32 = 30.;
/// The tabs of the details, as the tool window tabs of JetBrains IDEs.
const TABS_HEIGHT: f32 = 34.;
/// A line of the log, in the code font.
const LOG_LINE_HEIGHT: f32 = 18.;

pub fn init(cx: &mut App) {
    // ↑ / ↓ go through the list from its search field.
    let context = Some("PluginManager");
    crate::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNext, context),
            KeyBinding::new("up", SelectPrevious, context),
        ],
    );
}

/// Opens Settings on Plugins: the palette's «Plugins…», a notification about a plugin.
pub fn open(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    settings_view::open(workspace, Section::Plugins, window, cx);
}

/// «Install Plugin from Disk…»: picks a folder or an archive, asks about the plugin's
/// permissions, installs it, and shows it in Settings → Plugins.
pub fn install_from_disk(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let _ = workspace;
    run_install(cx.weak_entity(), None, window, cx);
}

/// The install flow: the file panel, reading the plugin, the question, installing. `manager` — the
/// Plugins page the flow started from: it then selects the plugin; without it, Settings open on
/// it.
fn run_install(
    workspace: WeakEntity<Workspace>,
    manager: Option<WeakEntity<PluginManager>>,
    window: &mut Window,
    cx: &mut App,
) {
    // A scenario can't drive the system file panel: it names the plugin in the environment.
    #[cfg(feature = "scenario")]
    if let Some(path) = std::env::var_os("FLUX_SCENARIO_INSTALL_PATH") {
        let path = PathBuf::from(path);
        window
            .spawn(cx, async move |cx| {
                install_path(path, workspace, manager, cx).await
            })
            .detach();
        return;
    }
    let paths = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: true,
        multiple: false,
        prompt: Some(tr("Install").into()),
    });
    window
        .spawn(cx, async move |cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            install_path(path, workspace, manager, cx).await
        })
        .detach();
}

/// Reads the plugin at `path`, asks the user, installs it.
async fn install_path(
    path: PathBuf,
    workspace: WeakEntity<Workspace>,
    manager: Option<WeakEntity<PluginManager>>,
    cx: &mut AsyncWindowContext,
) {
    let inspected = cx
        .background_spawn(async move { flux_plugin::install::inspect(&path) })
        .await;
    let candidate = match inspected {
        Ok(candidate) => candidate,
        Err(reason) => {
            Dialog::warning(tr("Can't install the plugin"))
                .message(reason)
                .primary(tr("OK"))
                .show_async(cx)
                .await;
            return;
        }
    };
    let name = translated(&candidate.entry, &candidate.entry.manifest.name).to_string();
    if let Some(problem) = candidate.entry.problem.clone() {
        Dialog::warning(trf("Can't install “{0}”", &[&name]))
            .message(problem)
            .primary(tr("OK"))
            .show_async(cx)
            .await;
        return;
    }
    if install_question(&candidate).show_async(cx).await != Some(INSTALL) {
        return;
    }
    let id = SharedString::from(candidate.entry.id().to_string());
    let installed = workspace.update(cx, |workspace, cx| {
        workspace
            .plugins
            .update(cx, |store, cx| store.install(candidate, cx))
    });
    match installed {
        // The window is gone.
        Err(_) => {}
        Ok(Err(reason)) => {
            Dialog::warning(trf("Couldn't install “{0}”", &[&name]))
                .message(reason)
                .primary(tr("OK"))
                .show_async(cx)
                .await;
        }
        Ok(Ok(())) => {
            let shown = manager.is_some_and(|manager| {
                manager
                    .update(cx, |manager, cx| manager.reveal(id.clone(), cx))
                    .is_ok()
            });
            if !shown {
                workspace
                    .update_in(cx, |workspace, window, cx| {
                        settings_view::open_plugin(workspace, id, window, cx)
                    })
                    .ok();
            }
        }
    }
}

/// The index of Install in [`install_question`].
pub(crate) const INSTALL: usize = 0;

/// Bundled plugins that are part of Flux: they can't be turned off (Flux needs a theme).
pub(crate) const ESSENTIAL: &[&str] = &["flux.themes"];

/// Whether the plugin is part of Flux ([`ESSENTIAL`]).
pub(crate) fn is_essential(id: &str) -> bool {
    ESSENTIAL.contains(&id)
}

/// The question before installing: who made the plugin and what it will be able to do. A plugin
/// with a broad permission (any server, any program, terminals, Claude Code sessions, a whole home
/// folder) is asked about as a warning, and those lines are in the warning tone.
pub(crate) fn install_question(candidate: &Candidate) -> Dialog {
    let entry = &candidate.entry;
    let manifest = &entry.manifest;
    let mut paragraphs: Vec<String> = Vec::new();
    if !manifest.authors.is_empty() {
        paragraphs.push(trf("By {0}", &[&manifest.authors.join(", ")]));
    }
    if candidate.kind == CandidateKind::Folder {
        paragraphs.push(
            tr("It will be linked as a plugin under development: Flux builds it with cargo and reloads it when it changes.")
                .to_string(),
        );
    }
    let permissions = manifest_lines(manifest, &|text| translated(entry, text).to_string());
    if permissions.is_empty() {
        paragraphs.push(tr("The plugin asks for no special permissions.").to_string());
    } else {
        paragraphs.push(tr("The plugin will be able to:").to_string());
    }
    let name = translated(entry, &manifest.name);
    let title = trf("Install “{0}” {1}?", &[&name, &manifest.version]);
    let mut dialog = if permissions.iter().any(|line| line.broad) {
        Dialog::warning(title)
    } else {
        Dialog::info(title)
    };
    dialog = dialog.message(paragraphs.join("\n\n"));
    for line in permissions {
        dialog = dialog.point(line.icon, line.text, line.broad);
    }
    dialog.primary(tr("Install")).cancel(tr("Cancel"))
}

/// What a permission lets a plugin do, in plain words.
#[derive(Debug, Clone, PartialEq)]
struct PermissionLine {
    icon: IconName,
    text: String,
    /// Broad — any server, any program (a shell counts: it runs any), terminals (typing in one runs
    /// anything), Claude Code sessions (they run with the rights the user gave Claude), the whole
    /// home folder or disk: drawn in the warning tone.
    broad: bool,
}

/// Programs that run any other program: a plugin allowed one of them may run anything.
const SHELLS: &[&str] = &[
    "sh",
    "bash",
    "zsh",
    "fish",
    "dash",
    "ksh",
    "csh",
    "tcsh",
    "env",
    "xargs",
    "sudo",
    "su",
    "osascript",
    "python",
    "python3",
    "node",
    "ruby",
    "perl",
    "deno",
    "bun",
];

/// What the permissions let a plugin do, in plain words: the project's files, the network, the
/// local server, programs, terminals, Claude Code sessions, every Claude session for remote work
/// and the tasks of other plugins (API 0.6), folders outside the project — a line each.
fn permission_lines(permissions: &Permissions) -> Vec<PermissionLine> {
    let line = |icon, text: String, broad| PermissionLine { icon, text, broad };
    let mut lines = Vec::new();
    match permissions.project {
        ProjectAccess::None => {}
        ProjectAccess::Read => lines.push(line(
            IconName::FolderOpen,
            tr("Read and search the files of the project").to_string(),
            false,
        )),
        ProjectAccess::Write => lines.push(line(
            IconName::Pencil,
            tr("Read, search and change the files of the project").to_string(),
            false,
        )),
    }
    if permissions.any_host() {
        lines.push(line(
            IconName::Globe,
            tr("Connect to any server on the internet").to_string(),
            true,
        ));
    } else if !permissions.network.is_empty() {
        lines.push(line(
            IconName::Globe,
            trf("Connect to {0}", &[&permissions.network.join(", ")]),
            false,
        ));
    }
    if permissions.server {
        lines.push(line(
            IconName::Plug,
            tr("Accept connections from programs on this Mac").to_string(),
            false,
        ));
    }
    if permissions.any_program() {
        lines.push(line(
            IconName::Command,
            tr("Run any program with your rights").to_string(),
            true,
        ));
    } else if !permissions.processes.is_empty() {
        let shell = permissions
            .processes
            .iter()
            .any(|program| SHELLS.contains(&program.as_str()));
        lines.push(line(
            IconName::Command,
            trf("Run programs: {0}", &[&permissions.processes.join(", ")]),
            shell,
        ));
    }
    if permissions.terminal {
        lines.push(line(
            IconName::Terminal,
            tr("Open terminals and type commands into them").to_string(),
            true,
        ));
    }
    if permissions.claude {
        lines.push(line(
            IconName::Agents,
            tr("Open agent sessions with its own requests").to_string(),
            true,
        ));
    }
    if permissions.claude_remote {
        lines.push(line(
            IconName::Agents,
            tr("Read and write in every agent session and answer requests for you").to_string(),
            true,
        ));
    }
    if permissions.tasks {
        lines.push(line(
            IconName::Checklist,
            tr("Read your tasks from other plugins and run their actions").to_string(),
            false,
        ));
    }
    if permissions.automations {
        lines.push(line(
            IconName::Flows,
            tr("Inspect and control automations, approve drafts, and stop all flows").to_string(),
            true,
        ));
    }
    for folder in &permissions.folders {
        let path = folder.path.trim_end_matches('/');
        let whole = matches!(path, "~" | "") || folder.path == "/";
        let shown = if path.is_empty() { "/" } else { path };
        let text = match folder.access {
            FolderAccess::Read => trf("Read the folder {0}", &[&shown]),
            FolderAccess::Write => trf("Read and change the folder {0}", &[&shown]),
        };
        lines.push(line(IconName::Folder, text, whole));
    }
    lines
}

/// What a plugin may do, in plain words: its permissions, and what API 0.5 and 0.6 add beyond
/// them — its own programs, which Flux downloads and runs (a native program has the user's rights:
/// drawn in the warning tone), its service, the tasks it gives, its actions in the pult, its tools
/// for Claude. `translate` gives the plugin's strings
/// (the tools' titles) in the interface language.
fn manifest_lines(manifest: &Manifest, translate: &dyn Fn(&str) -> String) -> Vec<PermissionLine> {
    let mut lines = permission_lines(&manifest.permissions);
    let platform = flux_plugin::manifest::helper_platform();
    for helper in &manifest.helpers {
        let host = platform
            .and_then(|platform| helper.platforms.get(platform))
            .map(|file| url_host(&file.url).to_string())
            .unwrap_or_default();
        let text = if host.is_empty() {
            trf("Download and run its own program {0}", &[&helper.name])
        } else {
            trf(
                "Download and run its own program {0} ({1})",
                &[&helper.name, &host],
            )
        };
        lines.push(PermissionLine {
            icon: IconName::Download,
            text,
            broad: true,
        });
    }
    if manifest.service {
        lines.push(PermissionLine {
            icon: IconName::Clock,
            text: tr("Keep working in the background while Flux is open").to_string(),
            broad: false,
        });
    }
    if manifest.task_source {
        lines.push(PermissionLine {
            icon: IconName::Checklist,
            text: tr("Give your tasks to other plugins that ask, and run its actions on them")
                .to_string(),
            broad: false,
        });
    }
    if !manifest.claude_actions.is_empty() {
        let titles = manifest
            .claude_actions
            .iter()
            .map(|action| translate(&action.title))
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(PermissionLine {
            icon: IconName::Agents,
            text: trf("Add to the sessions in the Agents console: {0}", &[&titles]),
            broad: false,
        });
    }
    let titles = |write: bool| {
        manifest
            .tools
            .iter()
            .filter(|tool| tool.write == write)
            .map(|tool| translate(&tool.title))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let (reading, changing) = (titles(false), titles(true));
    if !reading.is_empty() {
        lines.push(PermissionLine {
            icon: IconName::Agents,
            text: trf("Give agents tools: {0}", &[&reading]),
            broad: false,
        });
    }
    if !changing.is_empty() {
        lines.push(PermissionLine {
            icon: IconName::Agents,
            text: trf(
                "Give agents tools that ask you before acting: {0}",
                &[&changing],
            ),
            broad: false,
        });
    }
    lines
}

/// "https://github.com/a/b" → "github.com".
fn url_host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split(['/', '?', '#']).next().unwrap_or_default()
}

/// A string of the plugin's manifest in the interface language.
fn translated<'a>(entry: &'a PluginEntry, text: &'a str) -> &'a str {
    entry.translate(lang_code(), text)
}

/// A plugin as the page draws it: taken from the store, so drawing doesn't hold it.
#[derive(Clone)]
struct Shown {
    id: SharedString,
    entry: Arc<PluginEntry>,
    status: PluginStatus,
    log: PluginLog,
}

impl Shown {
    fn manifest(&self) -> &Manifest {
        &self.entry.manifest
    }

    fn name(&self) -> String {
        translated(&self.entry, &self.entry.manifest.name).to_string()
    }

    /// On: running, starting, or stopped by itself (the user didn't turn it off).
    fn on(&self) -> bool {
        is_on(&self.status)
    }

    fn available(&self) -> bool {
        !matches!(self.status, PluginStatus::Unavailable(_))
    }

    /// Whether the search query finds it: the name (as shown or in English), the id, the
    /// description, the authors.
    fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return true;
        }
        let manifest = self.manifest();
        [
            self.name(),
            manifest.name.clone(),
            manifest.id.clone(),
            translated(&self.entry, &manifest.description).to_string(),
            manifest.authors.join(" "),
        ]
        .iter()
        .any(|text| text.to_lowercase().contains(&query))
    }
}

fn is_on(status: &PluginStatus) -> bool {
    matches!(
        status,
        PluginStatus::Running | PluginStatus::Starting | PluginStatus::Stopped { .. }
    )
}

/// The groups of the list, in its order: what the author works on first.
const GROUPS: [PluginSource; 3] = [
    PluginSource::Dev,
    PluginSource::Installed,
    PluginSource::Bundled,
];

/// A folder that looks like a plugin but can't be read: its name, why, the full path on hover.
fn broken_row(index: usize, error: ScanError, ui: UiColors) -> impl IntoElement {
    let name = error
        .path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| error.path.to_string_lossy().into_owned());
    let path: SharedString = error.path.to_string_lossy().into_owned().into();
    div()
        .id(("broken-plugin", index))
        .px_2()
        .py_1p5()
        .flex()
        .gap_2()
        .rounded(px(ui::RADIUS_SM))
        .tooltip(ui::tooltip(path, None))
        .child(icon(IconName::Error, ui.error).size(px(14.)).mt_0p5())
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(div().truncate().text_color(ui.foreground).child(name))
                .child(
                    div()
                        .text_size(px(theme::TEXT_XS))
                        .text_color(ui.error)
                        .child(error.message),
                ),
        )
}

fn group_label(source: PluginSource) -> &'static str {
    match source {
        PluginSource::Dev => tr("Development"),
        PluginSource::Installed => tr("Downloaded"),
        PluginSource::Bundled => tr("Bundled"),
    }
}

/// The tabs of a plugin's details.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Overview,
    Permissions,
    Contributions,
    Log,
}

impl Tab {
    const ALL: [Tab; 4] = [
        Tab::Overview,
        Tab::Permissions,
        Tab::Contributions,
        Tab::Log,
    ];

    fn label(self) -> &'static str {
        match self {
            Tab::Overview => tr("Overview"),
            Tab::Permissions => tr("Permissions"),
            Tab::Contributions => tr("Contributions"),
            Tab::Log => tr("Log"),
        }
    }
}

/// The tabs at the top of the page, as in JetBrains IDEs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Marketplace,
    Installed,
}

impl Page {
    fn label(self) -> &'static str {
        match self {
            Page::Marketplace => tr("Marketplace"),
            Page::Installed => tr("Installed"),
        }
    }
}

pub enum PluginManagerEvent {
    /// «Settings» of a plugin: its page in Settings.
    OpenSettings(SharedString),
}

/// The Plugins page of Settings.
pub struct PluginManager {
    plugins: Entity<PluginStore>,
    workspace: WeakEntity<Workspace>,
    /// Marketplace or Installed.
    page: Page,
    /// The Marketplace, made when first shown.
    catalog: Option<Entity<PluginCatalog>>,
    search: Entity<TextInput>,
    /// The plugin shown on the right, by id.
    selected: Option<SharedString>,
    tab: Tab,
    /// The lines of the shown log, for its list; new ones scroll it to the bottom.
    log_lines: Vec<LogLine>,
    log_scroll: UniformListScrollHandle,
    /// The gear menu.
    menu: Option<OpenMenu>,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

struct OpenMenu {
    menu: Entity<ContextMenu>,
    position: Point<Pixels>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<PluginManagerEvent> for PluginManager {}

impl Focusable for PluginManager {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl PluginManager {
    pub fn new(
        plugins: Entity<PluginStore>,
        workspace: WeakEntity<Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search =
            cx.new(|cx| TextInput::new(tr("Search installed plugins"), cx).icon(IconName::Search));
        let subscriptions = vec![
            cx.subscribe(&search, |this, _, _: &InputEvent, cx| {
                this.keep_selection_listed(cx);
                cx.notify()
            }),
            cx.observe(&plugins, |this, _, cx| {
                this.plugins_changed(cx);
                cx.notify()
            }),
            // Updates offered on the Installed tab follow the catalog.
            cx.observe_global::<plugin_catalog::Catalog>(|_, cx| cx.notify()),
        ];
        let mut manager = Self {
            plugins,
            workspace,
            page: Page::Marketplace,
            catalog: None,
            search,
            selected: None,
            tab: Tab::Overview,
            log_lines: Vec::new(),
            log_scroll: UniformListScrollHandle::new(),
            menu: None,
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        manager.plugins_changed(cx);
        // The catalog is read for the updates of the Installed tab too.
        plugin_catalog::index(cx);
        plugin_catalog::ensure_fresh(cx);
        #[cfg(feature = "scenario")]
        manager.scenario_start(window, cx);
        #[cfg(not(feature = "scenario"))]
        let _ = window;
        if manager.page == Page::Marketplace {
            manager.catalog(cx);
        }
        manager
    }

    /// The Marketplace: made once, then kept with its search and selection.
    fn catalog(&mut self, cx: &mut Context<Self>) -> Entity<PluginCatalog> {
        if let Some(catalog) = &self.catalog {
            return catalog.clone();
        }
        let plugins = self.plugins.clone();
        let workspace = self.workspace.clone();
        let catalog = cx.new(|cx| PluginCatalog::new(plugins, workspace, cx));
        self.catalog = Some(catalog.clone());
        catalog
    }

    /// Shows a tab of the page; the focus goes to its search, as JetBrains IDEs do.
    pub fn set_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        if self.page != page {
            self.page = page;
            if page == Page::Marketplace {
                self.catalog(cx);
            }
            cx.notify();
        }
        self.focus_search(window, cx);
    }

    /// Shows a plugin on the right.
    pub fn select(&mut self, id: SharedString, cx: &mut Context<Self>) {
        if self.selected.as_ref() != Some(&id) {
            self.selected = Some(id);
            self.log_lines.clear();
            cx.notify();
        }
    }

    /// Shows a plugin even if the search would hide it (one just installed): the search is
    /// cleared.
    pub fn reveal(&mut self, id: SharedString, cx: &mut Context<Self>) {
        self.page = Page::Installed;
        if !self.search.read(cx).is_empty() {
            self.search.update(cx, |search, cx| search.set_text("", cx));
        }
        self.select(id, cx);
    }

    /// The Plugins page was opened: typing goes to the search.
    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match (self.page, &self.catalog) {
            (Page::Marketplace, Some(catalog)) => catalog.read(cx).focus_search(window, cx),
            _ => window.focus(&self.search.focus_handle(cx)),
        }
    }

    /// The catalog's newer versions of the installed plugins, by id.
    fn updates(&self, cx: &App) -> Vec<IndexEntry> {
        let Some(index) = plugin_catalog::peek(cx) else {
            return Vec::new();
        };
        plugin_catalog::updates(self.plugins.read(cx), &index)
    }

    /// The catalog's newer version of a plugin, if any.
    fn update_of(&self, id: &str, cx: &App) -> Option<IndexEntry> {
        self.updates(cx).into_iter().find(|entry| entry.id == id)
    }

    /// Updates every plugin the catalog has a newer version of.
    fn update_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for entry in self.updates(cx) {
            plugin_catalog::install(entry, self.workspace.clone(), window, cx);
        }
    }

    /// The plugins of the store, in the order of the list (groups, then the store's order).
    fn shown(&self, cx: &App) -> Vec<Shown> {
        let store = self.plugins.read(cx);
        let mut shown: Vec<Shown> = store
            .plugins()
            .iter()
            .map(|plugin| Shown {
                id: plugin.id().to_string().into(),
                entry: plugin.entry.clone(),
                status: plugin.status.clone(),
                log: plugin.log.clone(),
            })
            .collect();
        shown.sort_by_key(|plugin| {
            GROUPS
                .iter()
                .position(|group| *group == plugin.entry.source)
                .unwrap_or(GROUPS.len())
        });
        shown
    }

    fn query(&self, cx: &App) -> String {
        self.search.read(cx).text()
    }

    /// The plugins the list shows: those the search finds.
    fn listed(&self, cx: &App) -> Vec<Shown> {
        let query = self.query(cx);
        self.shown(cx)
            .into_iter()
            .filter(|plugin| plugin.matches(&query))
            .collect()
    }

    /// The store changed: icons for the new plugins, and a selection that still exists.
    fn plugins_changed(&mut self, cx: &mut Context<Self>) {
        for plugin in self.shown(cx) {
            if plugin.manifest().icon.is_some() {
                icons::register_plugin_files(&plugin.id, plugin.entry.files.clone());
            }
        }
        self.keep_selection_listed(cx);
    }

    /// The selection follows the list: a plugin that went away or that the search hides gives
    /// way to the first one listed.
    fn keep_selection_listed(&mut self, cx: &mut Context<Self>) {
        let listed = self.listed(cx);
        let kept = self
            .selected
            .as_ref()
            .is_some_and(|id| listed.iter().any(|plugin| &plugin.id == id));
        if !kept {
            self.selected = listed.first().map(|plugin| plugin.id.clone());
            self.log_lines.clear();
        }
    }

    fn select_next(&mut self, _: &SelectNext, _: &mut Window, cx: &mut Context<Self>) {
        match (self.page, &self.catalog) {
            (Page::Marketplace, Some(catalog)) => {
                catalog.update(cx, |catalog, cx| catalog.select_next(1, cx))
            }
            _ => self.move_selection(1, cx),
        }
    }

    fn select_previous(&mut self, _: &SelectPrevious, _: &mut Window, cx: &mut Context<Self>) {
        match (self.page, &self.catalog) {
            (Page::Marketplace, Some(catalog)) => {
                catalog.update(cx, |catalog, cx| catalog.select_next(-1, cx))
            }
            _ => self.move_selection(-1, cx),
        }
    }

    fn move_selection(&mut self, step: isize, cx: &mut Context<Self>) {
        let listed = self.listed(cx);
        if listed.is_empty() {
            return;
        }
        let current = self
            .selected
            .as_ref()
            .and_then(|id| listed.iter().position(|plugin| &plugin.id == id));
        let next = match current {
            Some(index) => (index as isize + step).clamp(0, listed.len() as isize - 1) as usize,
            None => 0,
        };
        self.select(listed[next].id.clone(), cx);
    }

    fn set_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if self.tab != tab {
            self.tab = tab;
            self.log_lines.clear();
            cx.notify();
        }
    }

    fn set_enabled(&mut self, id: &str, enabled: bool, cx: &mut Context<Self>) {
        if !enabled && is_essential(id) {
            return;
        }
        self.plugins
            .update(cx, |store, cx| store.set_enabled(id, enabled, cx));
        cx.notify();
    }

    /// «Install Plugin from Disk…» of the gear menu (or the palette while the page has the
    /// focus): the installed plugin gets selected here.
    fn install(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        run_install(self.workspace.clone(), Some(cx.weak_entity()), window, cx);
    }

    /// «Reload Development Plugins»: every plugin under development is rebuilt and reloaded.
    fn reload_dev(&mut self, cx: &mut Context<Self>) {
        let dev: Vec<SharedString> = self
            .shown(cx)
            .into_iter()
            .filter(|plugin| plugin.entry.source == PluginSource::Dev && plugin.on())
            .map(|plugin| plugin.id)
            .collect();
        self.plugins.update(cx, |store, cx| {
            for id in &dev {
                store.reload(id, cx);
            }
        });
    }

    /// Asks, then removes an installed plugin or unlinks one under development.
    fn uninstall(&mut self, plugin: &Shown, window: &mut Window, cx: &mut Context<Self>) {
        let name = plugin.name();
        let message = match plugin.entry.source {
            PluginSource::Dev => {
                tr("Flux stops using the plugin's folder; the folder itself stays on disk.")
            }
            _ => tr("The plugin is deleted; its data and settings stay, in case it comes back."),
        };
        let answer = Dialog::warning(trf("Uninstall “{0}”?", &[&name]))
            .message(message)
            .danger(tr("Uninstall"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        let id = plugin.id.clone();
        let plugins = self.plugins.clone();
        cx.spawn_in(window, async move |_, cx| {
            if answer.await != Some(0) {
                return;
            }
            let result = plugins.update(cx, |store, cx| store.uninstall(&id, cx));
            if let Ok(Err(reason)) = result {
                Dialog::warning(trf("Couldn't uninstall “{0}”", &[&name]))
                    .message(reason)
                    .primary(tr("OK"))
                    .show_async(cx)
                    .await;
            }
        })
        .detach();
    }

    /// What stopped the plugin, in full: the error and its details (the backtrace, the build
    /// output).
    fn show_stop_details(&mut self, plugin: &Shown, window: &mut Window, cx: &mut Context<Self>) {
        let PluginStatus::Stopped { error, details } = &plugin.status else {
            return;
        };
        let mut dialog = Dialog::warning(trf("“{0}” stopped", &[&plugin.name()]))
            .message(error.clone())
            .primary(tr("OK"));
        if !details.is_empty() {
            dialog = dialog.details(details.clone());
        }
        // The answer doesn't matter: the dialog only tells.
        drop(dialog.show(window, cx));
    }

    fn open_menu(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        // The items' actions are dispatched where the focus was: here, so the page handles them.
        window.focus(&self.focus_handle);
        let has_dev = self
            .shown(cx)
            .iter()
            .any(|plugin| plugin.entry.source == PluginSource::Dev);
        let menu = cx.new(|cx| {
            ContextMenu::new(window, cx)
                .entry(tr("Install Plugin from Disk…"), plugins::InstallFromDisk)
                .entry(
                    tr("Check for Updates"),
                    crate::plugin_updates::CheckForUpdates,
                )
                .separator()
                .entry_if(
                    has_dev,
                    tr("Reload Development Plugins"),
                    plugins::ReloadDevPlugins,
                )
        });
        let focus = menu.focus_handle(cx);
        let subscriptions = [
            cx.subscribe_in(&menu, window, |this, menu, _: &DismissEvent, window, cx| {
                this.close_menu(menu, window, cx)
            }),
            cx.on_focus_out(&focus, window, {
                let menu = menu.clone();
                move |this, _, window, cx| this.close_menu(&menu, window, cx)
            }),
        ];
        window.focus(&focus);
        self.menu = Some(OpenMenu {
            menu,
            position,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    fn close_menu(
        &mut self,
        menu: &Entity<ContextMenu>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.menu.as_ref().is_none_or(|open| open.menu != *menu) {
            return;
        }
        let had_focus = menu.focus_handle(cx).contains_focused(window, cx);
        self.menu = None;
        if had_focus {
            window.focus(&self.focus_handle);
        }
        cx.notify();
    }

    /// The scenario's start (the `scenario` feature): `FLUX_SCENARIO_PLUGIN=<id>` selects a
    /// plugin, `FLUX_SCENARIO_PLUGIN_TAB=permissions|contributions|log` a tab,
    /// `FLUX_SCENARIO_INSTALL_PATH` starts installing that path.
    #[cfg(feature = "scenario")]
    fn scenario_start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Ok(id) = std::env::var("FLUX_SCENARIO_PLUGIN") {
            self.selected = Some(id.into());
            self.page = Page::Installed;
        }
        match std::env::var("FLUX_SCENARIO_PLUGINS_PAGE").as_deref() {
            Ok("installed") => self.page = Page::Installed,
            Ok("marketplace") => self.page = Page::Marketplace,
            _ => {}
        }
        if let Ok(tab) = std::env::var("FLUX_SCENARIO_PLUGIN_TAB") {
            self.tab = match tab.as_str() {
                "permissions" => Tab::Permissions,
                "contributions" => Tab::Contributions,
                "log" => Tab::Log,
                _ => Tab::Overview,
            };
            // A log to look at: sample lines of every level.
            if self.tab == Tab::Log
                && let Some(plugin) = self
                    .selected
                    .as_ref()
                    .and_then(|id| self.shown(cx).into_iter().find(|p| &p.id == id))
            {
                for index in 0..40 {
                    let level = [Level::Info, Level::Debug, Level::Warn, Level::Info][index % 4];
                    plugin
                        .log
                        .write(level, &format!("line {index}: scanned 12 files"));
                }
                plugin.log.write(
                    Level::Error,
                    "panicked at src/lib.rs:42: index out of bounds",
                );
            }
        }
        if std::env::var_os("FLUX_SCENARIO_INSTALL_PATH").is_some() {
            self.page = Page::Installed;
            let manager = cx.weak_entity();
            let workspace = self.workspace.clone();
            window.defer(cx, move |window, cx| {
                run_install(workspace, Some(manager), window, cx)
            });
        }
    }
}

// --- Drawing ---

impl PluginManager {
    /// The page's title, a line about plugins, the tabs, and the gear menu.
    fn render_header(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let menu_open = self.menu.is_some();
        let updates = self.updates(cx).len();
        let tabs = [Page::Marketplace, Page::Installed].map(|page| {
            let active = self.page == page;
            div()
                .id(SharedString::from(format!("plugins-page-{page:?}")))
                .h(px(26.))
                .px_3()
                .flex()
                .items_center()
                .gap_1p5()
                .rounded(px(ui::RADIUS_SM))
                .cursor_pointer()
                .font_weight(FontWeight::MEDIUM)
                .when(active, |tab| tab.bg(ui.pressed).text_color(ui.foreground))
                .when(!active, |tab| {
                    tab.text_color(ui.text_muted)
                        .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.set_page(page, window, cx)
                }))
                .child(page.label())
                .when(page == Page::Installed && updates > 0, |tab| {
                    tab.child(ui::badge(updates.to_string(), ui.accent_text))
                })
        });
        div()
            .flex_none()
            .px_4()
            .pt_4()
            .pb_3()
            .flex()
            .items_start()
            .gap_3()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(theme::TEXT_LG))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr("Plugins")),
                    )
                    .child(div().text_color(ui.text_muted).child(tr(
                        "Plugins add commands, tool windows and settings. Each runs in its own sandbox: a plugin can't crash Flux, and it reaches only what its permissions allow.",
                    ))),
            )
            .child(
                div()
                    .flex_none()
                    .p_0p5()
                    .flex()
                    .gap_0p5()
                    .rounded(px(ui::RADIUS_MD))
                    .bg(ui.input_background)
                    .border_1()
                    .border_color(ui.island_border)
                    .children(tabs),
            )
            .child(
                ui::toggle_button("plugins-gear", IconName::Settings, menu_open, ui)
                    .tooltip(ui::tooltip(tr("Install and Reload"), None))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.open_menu(event.position, window, cx)
                        }),
                    ),
            )
    }

    /// The list: the search field, the updates, then the groups of plugins; at the bottom, whether
    /// Flux looks for updates when it starts.
    fn render_list(&self, listed: &[Shown], any: bool, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let mut rows: Vec<AnyElement> = Vec::new();
        let updates = self.updates(cx).len();
        if updates > 0 {
            rows.push(
                div()
                    .mx_1()
                    .mb_1()
                    .px_2()
                    .py_1p5()
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded(px(ui::RADIUS_SM))
                    .bg(UiColors::tint(ui.accent, 0.10))
                    .child(icon(IconName::Download, ui.accent_text).size(px(13.)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.foreground)
                            .child(trn(updates, "{n} update", "{n} updates")),
                    )
                    .child(
                        div()
                            .id("plugins-update-all")
                            .flex_none()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.accent_text)
                            .cursor_pointer()
                            .hover(|style| style.underline())
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.update_all(window, cx)
                            }))
                            .child(tr("Update All")),
                    )
                    .into_any_element(),
            );
        }
        for group in GROUPS {
            let members: Vec<&Shown> = listed
                .iter()
                .filter(|plugin| plugin.entry.source == group)
                .collect();
            if members.is_empty() {
                continue;
            }
            rows.push(
                div()
                    .px_2()
                    .pt_2()
                    .pb_1()
                    .child(ui::section_label(group_label(group), ui))
                    .into_any_element(),
            );
            for plugin in members {
                rows.push(self.render_row(plugin, cx).into_any_element());
            }
        }
        // Folders whose manifest can't be read: listed, so that a plugin under development with a
        // mistake in its manifest doesn't just vanish.
        let broken: Vec<ScanError> = self.plugins.read(cx).scan_errors().to_vec();
        if !broken.is_empty() && self.search.read(cx).is_empty() {
            rows.push(
                div()
                    .px_2()
                    .pt_2()
                    .pb_1()
                    .child(ui::section_label(tr("Couldn't Load"), ui))
                    .into_any_element(),
            );
            for (index, error) in broken.into_iter().enumerate() {
                rows.push(broken_row(index, error, ui).into_any_element());
            }
        }
        let body = if rows.is_empty() {
            let (title, hint) = if any {
                (
                    tr("No plugins found").to_string(),
                    tr("Search looks in names, descriptions and authors.").to_string(),
                )
            } else {
                (
                    tr("No plugins yet").to_string(),
                    tr("Install one from a folder or an archive: the gear menu above.").to_string(),
                )
            };
            div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .px_4()
                .text_center()
                .child(icon(IconName::Puzzle, ui.dim).size(px(24.)))
                .child(div().text_color(ui.text_muted).child(title))
                .child(
                    div()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.dim)
                        .child(hint),
                )
                .into_any_element()
        } else {
            div()
                .id("plugin-list")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px_1()
                .pb_1()
                .flex()
                .flex_col()
                .gap_0p5()
                .children(rows)
                .into_any_element()
        };
        let check = settings::check_plugin_updates(cx);
        let footer = div()
            .flex_none()
            .px_2p5()
            .py_2()
            .flex()
            .items_center()
            .gap_2()
            .border_t_1()
            .border_color(ui.divider)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(tr("Check for updates at start")),
            )
            .child(
                ui::switch("plugins-check-updates", check, ui).on_click(cx.listener(
                    move |_, _: &ClickEvent, _, cx| {
                        settings::set_check_plugin_updates(!check, cx);
                        cx.notify()
                    },
                )),
            );
        div()
            .flex_none()
            .w(px(LIST_WIDTH))
            .h_full()
            .flex()
            .flex_col()
            .rounded(px(ui::RADIUS_MD))
            .border_1()
            .border_color(ui.island_border)
            .child(div().flex_none().p_2().child(self.search.clone()))
            .child(body)
            .child(footer)
    }

    /// A plugin in the list: its icon, name and version, what it's doing, and its switch.
    fn render_row(&self, plugin: &Shown, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let selected = self.selected.as_ref() == Some(&plugin.id);
        let on = plugin.on();
        let available = plugin.available();
        let (mut status, mut status_color) = status_line(plugin, ui);
        if let Some(update) = self.update_of(&plugin.id, cx)
            && plugin_catalog::progress(&plugin.id, cx).is_none()
        {
            status = trf("Update available: {0}", &[&update.version]).into();
            status_color = ui.accent_text;
        }
        if let Some(progress) = plugin_catalog::progress(&plugin.id, cx) {
            status = progress.label().into();
            status_color = ui.accent_text;
        }
        let essential = is_essential(&plugin.id);
        let id = plugin.id.clone();
        let switch_id = plugin.id.clone();
        div()
            .id(SharedString::from(format!("plugin-row-{}", plugin.id)))
            .flex()
            .items_center()
            .gap_2p5()
            .px_2()
            .py_1p5()
            .rounded(px(ui::RADIUS_SM))
            .cursor_pointer()
            .when(selected, |row| row.bg(ui.list_selected))
            .when(!selected, |row| row.hover(move |style| style.bg(ui.hover)))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.select(id.clone(), cx)))
            .child(plugin_icon(
                plugin,
                LIST_ICON,
                if on { ui.text_muted } else { ui.dim },
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap_1p5()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if on { ui.foreground } else { ui.text_muted })
                                    .child(plugin.name()),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(px(theme::TEXT_XS))
                                    .text_color(ui.dim)
                                    .child(plugin.manifest().version.clone()),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(status_color)
                            .truncate()
                            .child(status),
                    ),
            )
            .when(!essential, |row| {
                // Unavailable: dimmed, no hover; the change fades.
                row.child(
                    ui::available(
                        ui::switch(
                            SharedString::from(format!("plugin-switch-{}", plugin.id)),
                            on,
                            ui,
                        ),
                        available,
                    )
                    .when(available, |switch| {
                        switch.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.set_enabled(&switch_id, !on, cx)
                        }))
                    }),
                )
            })
    }

    /// The selected plugin: who it is, its buttons, the tabs.
    fn render_details(&mut self, plugin: &Shown, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let manifest = plugin.manifest().clone();
        // Where it comes from (a badge: a word for one plugin, unlike the list's group labels); a
        // downloaded plugin needs none.
        let source = match plugin.entry.source {
            PluginSource::Bundled if is_essential(&plugin.id) => {
                Some((tr("Part of Flux"), ui.text_muted))
            }
            PluginSource::Bundled => Some((tr("Built-in"), ui.text_muted)),
            PluginSource::Installed => None,
            PluginSource::Dev => Some((tr("Development"), ui.amber)),
        };
        let mut meta: Vec<AnyElement> = Vec::new();
        if !manifest.authors.is_empty() {
            meta.push(
                div()
                    .min_w_0()
                    .truncate()
                    .child(manifest.authors.join(", "))
                    .into_any_element(),
            );
        }
        if let Some(repository) = manifest.repository.clone() {
            let shown = repository
                .trim_start_matches("https://")
                .trim_start_matches("http://")
                .to_string();
            meta.push(
                div()
                    .id("plugin-repository")
                    .min_w_0()
                    .truncate()
                    .text_color(ui.accent_text)
                    .cursor_pointer()
                    .hover(|style| style.underline())
                    .on_click(move |_, _, cx| cx.open_url(&repository))
                    .child(shown)
                    .into_any_element(),
            );
        }
        let identity = div()
            .flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .flex_none()
                    .size(px(DETAILS_ICON + 14.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(ui::RADIUS_MD))
                    .bg(ui.input_background)
                    .border_1()
                    .border_color(ui.island_border)
                    .child(plugin_icon(
                        plugin,
                        DETAILS_ICON - 8.,
                        if plugin.on() { ui.accent_text } else { ui.dim },
                    )),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(theme::TEXT_LG))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(plugin.name()),
                            )
                            .child(ui::badge(manifest.version.clone(), ui.text_muted))
                            .children(source.map(|(label, color)| ui::badge(label, color))),
                    )
                    .when(!meta.is_empty(), |column| {
                        column.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .text_size(px(theme::TEXT_SM))
                                .text_color(ui.text_muted)
                                .children(dot_separated(meta, ui)),
                        )
                    }),
            );
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .rounded(px(ui::RADIUS_MD))
            .border_1()
            .border_color(ui.island_border)
            .child(
                div()
                    .flex_none()
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(identity)
                    .child(self.render_buttons(plugin, cx))
                    .children(self.render_status_banner(plugin, cx)),
            )
            .child(self.render_tabs(cx))
            .child(ui::divider(ui))
            .child(self.render_tab(plugin, cx))
    }

    /// The plugin's buttons: on / off, restart, reload, settings, uninstall.
    fn render_buttons(&self, plugin: &Shown, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let on = plugin.on();
        let mut buttons: Vec<AnyElement> = Vec::new();
        // The catalog's newer version: Update first, as JetBrains IDEs put it.
        match (
            plugin_catalog::progress(&plugin.id, cx),
            self.update_of(&plugin.id, cx),
        ) {
            (Some(progress), _) => {
                buttons.push(
                    div()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.accent_text)
                        .child(progress.label())
                        .into_any_element(),
                );
                if !progress.installing() {
                    let id = plugin.id.clone();
                    buttons.push(
                        ui::text_button("plugin-update-cancel", tr("Cancel"), false, ui)
                            .on_click(move |_, _, cx| plugin_catalog::cancel(&id, cx))
                            .into_any_element(),
                    );
                }
            }
            (None, Some(update)) => {
                let label = trf("Update to {0}", &[&update.version]);
                buttons.push(
                    ui::primary_button("plugin-update", label, true, ui)
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            plugin_catalog::install(
                                update.clone(),
                                this.workspace.clone(),
                                window,
                                cx,
                            )
                        }))
                        .into_any_element(),
                );
            }
            (None, None) => {}
        }
        if plugin.available() && !is_essential(&plugin.id) {
            let id = plugin.id.clone();
            let button = if on {
                ui::text_button("plugin-disable", tr("Disable"), false, ui)
            } else {
                ui::primary_button("plugin-enable", tr("Enable"), true, ui)
            };
            buttons.push(
                button
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.set_enabled(&id, !on, cx)
                    }))
                    .into_any_element(),
            );
        }
        if matches!(plugin.status, PluginStatus::Stopped { .. }) {
            let id = plugin.id.clone();
            buttons.push(
                ui::text_button("plugin-restart", tr("Restart"), false, ui)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.plugins.update(cx, |store, cx| store.restart(&id, cx))
                    }))
                    .into_any_element(),
            );
        }
        if plugin.entry.source == PluginSource::Dev && on {
            let id = plugin.id.clone();
            buttons.push(
                ui::text_button("plugin-reload", tr("Reload"), false, ui)
                    .tooltip(ui::tooltip(
                        tr("Builds the plugin with cargo and loads it again"),
                        None,
                    ))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.plugins.update(cx, |store, cx| store.reload(&id, cx))
                    }))
                    .into_any_element(),
            );
        }
        if on && plugin.manifest().has_settings_page() {
            let id = plugin.id.clone();
            buttons.push(
                ui::text_button("plugin-settings", tr("Settings"), false, ui)
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                        cx.emit(PluginManagerEvent::OpenSettings(id.clone()))
                    }))
                    .into_any_element(),
            );
        }
        if plugin.entry.source != PluginSource::Bundled {
            let shown = plugin.clone();
            buttons.push(div().flex_1().into_any_element());
            buttons.push(
                ui::text_button("plugin-uninstall", tr("Uninstall"), true, ui)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.uninstall(&shown, window, cx)
                    }))
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1p5()
            .children(buttons)
    }

    /// Why the plugin isn't running, when it's not: stopped by itself, or unavailable.
    fn render_status_banner(&self, plugin: &Shown, cx: &mut Context<Self>) -> Option<Div> {
        let ui = Theme::ui(cx);
        let (color, icon_name, text, details) = match &plugin.status {
            PluginStatus::Stopped { error, details } => (
                ui.error,
                IconName::Error,
                trf("Stopped: {0}", &[error]),
                !details.is_empty(),
            ),
            PluginStatus::Unavailable(reason) => (
                ui.warning,
                IconName::Warning,
                unavailable_reason(&plugin.entry, reason),
                false,
            ),
            _ => return None,
        };
        let shown = plugin.clone();
        Some(
            div()
                .flex()
                .items_start()
                .gap_2()
                .px_2p5()
                .py_2()
                .rounded(px(ui::RADIUS_SM))
                .bg(UiColors::tint(color, 0.10))
                .border_1()
                .border_color(UiColors::tint(color, 0.30))
                .child(div().pt(px(2.)).child(icon(icon_name, color).size(px(13.))))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.foreground)
                        .child(text),
                )
                .when(details, |banner| {
                    banner.child(
                        div()
                            .id("plugin-stop-details")
                            .flex_none()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.accent_text)
                            .cursor_pointer()
                            .hover(|style| style.underline())
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.show_stop_details(&shown, window, cx)
                            }))
                            .child(tr("Details")),
                    )
                }),
        )
    }

    /// The tabs: Overview, Permissions, Contributions, Log.
    fn render_tabs(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let tabs = Tab::ALL.into_iter().map(|tab| {
            let active = self.tab == tab;
            let group = SharedString::from(format!("plugin-tab-{tab:?}"));
            div()
                .id(group.clone())
                .group(group.clone())
                .relative()
                .h_full()
                .flex()
                .items_center()
                .cursor_pointer()
                .child(
                    // An id: the label's color fades under the pointer.
                    ui::section_label(tab.label(), ui)
                        .id("label")
                        .when(active, |label| label.text_color(ui.foreground))
                        .when(!active, |label| {
                            label.group_hover(group.clone(), move |style| {
                                style.text_color(ui.text_muted)
                            })
                        }),
                )
                // The active tab is underlined with the accent.
                .when(active, |tab| {
                    tab.child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom(px(6.))
                            .h(px(2.))
                            .rounded(px(1.))
                            .bg(ui.accent),
                    )
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.set_tab(tab, cx)))
        });
        div()
            .flex_none()
            .h(px(TABS_HEIGHT))
            .px_3()
            .flex()
            .items_center()
            .gap_4()
            .children(tabs)
    }

    fn render_tab(&mut self, plugin: &Shown, cx: &mut Context<Self>) -> AnyElement {
        match self.tab {
            Tab::Log => self.render_log(plugin, cx).into_any_element(),
            tab => {
                let content = match tab {
                    Tab::Overview => self.render_overview(plugin, cx),
                    Tab::Permissions => self.render_permissions(plugin, cx),
                    _ => self.render_contributions(plugin, cx),
                };
                div()
                    .id("plugin-tab-content")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_3()
                    .child(content)
                    .into_any_element()
            }
        }
    }

    /// The description (Markdown), then the facts: the id, the API, the folder.
    fn render_overview(&self, plugin: &Shown, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let manifest = plugin.manifest();
        let description = translated(&plugin.entry, &manifest.description);
        let text = if description.trim().is_empty() {
            div()
                .text_color(ui.dim)
                .child(tr("The plugin has no description."))
                .into_any_element()
        } else {
            crate::markdown::render(
                &crate::markdown::parse(description),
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
                    .child(tilde(dir))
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
            .child(ui::divider(ui))
            .child(facts_view(facts, ui))
    }

    /// What the plugin may do beyond the API, in plain words, and what the sandbox keeps from it.
    fn render_permissions(&self, plugin: &Shown, cx: &mut Context<Self>) -> Div {
        permissions_view(plugin.manifest(), Theme::ui(cx))
    }
}

/// What a plugin may do beyond the API, in plain words, and what the sandbox keeps from it: the
/// Permissions tab of the Installed and of the Marketplace.
pub(crate) fn permissions_view(manifest: &Manifest, ui: UiColors) -> Div {
    let lines = manifest_lines(manifest, &|text| text.to_string());
    let list = if lines.is_empty() {
        vec![permission_row(
            IconName::CheckCircle,
            ui.success,
            tr("Asks for no special permissions").into(),
            ui.foreground,
            ui,
        )]
    } else {
        lines
            .into_iter()
            .map(|line| {
                let (glyph, text) = if line.broad {
                    (ui.warning, ui.warning)
                } else {
                    (ui.accent_text, ui.foreground)
                };
                permission_row(line.icon, glyph, line.text.into(), text, ui)
            })
            .collect()
    };
    div()
            .flex()
            .flex_col()
            .gap_3()
            .child(div().flex().flex_col().gap_1().children(list))
            .child(
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(tr(
                        "Every plugin may show notifications and questions, and add what its manifest declares. Beyond that, the sandbox lets it reach only its own folder and what is listed here: no other files, no network, no programs.",
                    )),
            )
}

impl PluginManager {
    /// What the plugin adds to the window: commands, tool windows, status bar items, languages,
    /// language servers, themes, icon sets, settings; what of them couldn't be read.
    fn render_contributions(&self, plugin: &Shown, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let manifest = plugin.manifest();
        let entry = plugin.entry.clone();
        let names = ContributionNames {
            themes: crate::theme::available(cx)
                .into_iter()
                .filter(|theme| {
                    theme
                        .plugin
                        .as_ref()
                        .is_some_and(|owner| owner.as_ref() == plugin.id.as_ref())
                })
                .map(|theme| {
                    let appearance = match theme.appearance {
                        crate::theme::Appearance::Light => "light",
                        crate::theme::Appearance::Dark => "dark",
                    };
                    (theme.name.to_string(), appearance.to_string())
                })
                .collect(),
            icon_themes: crate::icon_themes::available()
                .into_iter()
                .filter(|icons| icons.plugin == plugin.id)
                .map(|icons| icons.name.to_string())
                .collect(),
            problems: crate::contributions::problems(&plugin.id, cx),
        };
        let default_agent = crate::agent_registry::default_agent_name(cx);
        let translate = move |text: &str| {
            crate::claude_actions::substitute_agent_name(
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
    fn render_log(&mut self, plugin: &Shown, cx: &mut Context<Self>) -> Div {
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
            .children(path.filter(|path| path.exists()).map(|path| {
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

impl Render for PluginManager {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.page {
            Page::Marketplace => self.catalog(cx).into_any_element(),
            Page::Installed => self.render_installed(cx).into_any_element(),
        };
        div()
            .key_context("PluginManager")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::select_previous))
            .on_action(
                cx.listener(|this, _: &plugins::InstallFromDisk, window, cx| {
                    this.install(window, cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &plugins::ReloadDevPlugins, _, cx| this.reload_dev(cx)),
            )
            .size_full()
            .flex()
            .flex_col()
            .child(self.render_header(cx))
            .child(body)
            .child(ContextMenu::slot(
                "plugins-menu",
                self.menu.as_ref().map(|menu| (&menu.menu, menu.position)),
            ))
    }
}

impl PluginManager {
    /// The Installed tab: the list and the selected plugin.
    fn render_installed(&mut self, cx: &mut Context<Self>) -> Div {
        let any = !self.plugins.read(cx).plugins().is_empty();
        let listed = self.listed(cx);
        let selected = self
            .selected
            .as_ref()
            .and_then(|id| listed.iter().find(|plugin| &plugin.id == id))
            .cloned();
        let details = match selected {
            Some(plugin) => self.render_details(&plugin, cx).into_any_element(),
            None => {
                let ui = Theme::ui(cx);
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(ui::RADIUS_MD))
                    .border_1()
                    .border_color(ui.island_border)
                    .text_color(ui.dim)
                    .child(tr("Select a plugin to see its details"))
                    .into_any_element()
            }
        };
        div()
            .flex_1()
            .min_h_0()
            .px_4()
            .pb_4()
            .flex()
            .gap_3()
            .child(self.render_list(&listed, any, cx))
            .child(details)
    }
}

/// What a plugin is doing, as its row says it, and the color.
fn status_line(plugin: &Shown, ui: UiColors) -> (SharedString, Hsla) {
    match &plugin.status {
        PluginStatus::Running => (tr("Running").into(), ui.dim),
        PluginStatus::Starting => (tr("Starting…").into(), ui.accent_text),
        PluginStatus::Stopped { error, .. } => (trf("Stopped: {0}", &[error]).into(), ui.error),
        PluginStatus::Unavailable(reason) => {
            (unavailable_reason(&plugin.entry, reason).into(), ui.warning)
        }
        PluginStatus::Disabled => (tr("Disabled").into(), ui.dim),
    }
}

/// Why a plugin can't run, in the interface language: the registry's reasons are English.
fn unavailable_reason(entry: &PluginEntry, reason: &str) -> String {
    let manifest = &entry.manifest;
    if !flux_plugin::supports_api(&manifest.api) {
        return trf(
            "Built for plugin API {0}; this Flux runs {1}",
            &[
                &manifest.api,
                &flux_plugin::SUPPORTED_API_VERSIONS.join(", "),
            ],
        );
    }
    match &manifest.wasm {
        Some(wasm) if reason == format!("The component {wasm} is missing") => {
            trf("The component {0} is missing", &[wasm])
        }
        _ => reason.to_string(),
    }
}

/// The plugin's icon from its manifest (a monochrome SVG of its folder), or a puzzle piece.
fn plugin_icon(plugin: &Shown, size: f32, color: Hsla) -> AnyElement {
    match &plugin.manifest().icon {
        Some(file) => svg()
            .path(icons::plugin_asset(&plugin.id, file))
            .flex_none()
            .size(px(size))
            .text_color(color)
            .into_any_element(),
        None => icon(IconName::Puzzle, color)
            .flex_none()
            .size(px(size))
            .into_any_element(),
    }
}

/// Elements with a dot between them: "Egor Ageev · github.com/…".
pub(crate) fn dot_separated(items: Vec<AnyElement>, ui: UiColors) -> Vec<AnyElement> {
    let mut joined = Vec::new();
    for (index, item) in items.into_iter().enumerate() {
        if index > 0 {
            joined.push(
                div()
                    .flex_none()
                    .text_color(ui.dim)
                    .child("·")
                    .into_any_element(),
            );
        }
        joined.push(item);
    }
    joined
}

pub(crate) fn code_text(text: impl Into<SharedString>, ui: UiColors) -> AnyElement {
    div()
        .font_family(theme::code_font())
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.foreground)
        .child(text.into())
        .into_any_element()
}

/// A row of the Permissions tab: the icon and the text, in the warning tone for a broad
/// permission. A long list of hosts wraps.
fn permission_row(
    name: IconName,
    color: Hsla,
    text: SharedString,
    text_color: Hsla,
    ui: UiColors,
) -> AnyElement {
    div()
        .flex()
        .items_start()
        .gap_2p5()
        .px_2()
        .py_1p5()
        .rounded(px(ui::RADIUS_SM))
        .bg(ui.input_background)
        .child(
            div()
                .flex_none()
                .pt(px(2.))
                .child(icon(name, color).size(px(14.))),
        )
        .child(div().flex_1().min_w_0().text_color(text_color).child(text))
        .into_any_element()
}

/// Facts of a plugin: a label and a value a row (the Overview of the Installed and of the
/// Marketplace).
pub(crate) fn facts_view(facts: Vec<(&'static str, AnyElement)>, ui: UiColors) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .children(facts.into_iter().map(|(label, value)| {
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .flex_none()
                        .w(px(110.))
                        .text_color(ui.dim)
                        .child(label),
                )
                .child(div().flex_1().min_w_0().child(value))
        }))
}

/// What a plugin adds, from its manifest (the Contributions tab of the Installed and of the
/// Marketplace): commands, tool windows, context menus, status bar items, languages, language
/// servers, color themes, icon sets; then `problems` — what of them couldn't be read. Theme and
/// icon set names come from their files: `themes` and `icon_themes` when known, else the files.
pub(crate) fn contribution_sections(
    manifest: &Manifest,
    translate: &dyn Fn(&str) -> String,
    names: ContributionNames,
    ui: UiColors,
) -> Vec<AnyElement> {
    let mut sections: Vec<AnyElement> = Vec::new();
    if !manifest.commands.is_empty() {
        let category =
            |category: &Option<String>| translate(category.as_deref().unwrap_or(&manifest.name));
        let rows = manifest.commands.iter().map(|command| {
            contribution_row(
                IconName::Command,
                format!(
                    "{}: {}",
                    category(&command.category),
                    translate(&command.title)
                ),
                command.keys.as_deref(),
                ui,
            )
        });
        sections.push(contribution_section(tr("Commands"), rows, ui));
    }
    if !manifest.tool_windows.is_empty() {
        let rows = manifest.tool_windows.iter().map(|window| {
            contribution_row(
                IconName::Sidebar,
                translate(&window.title),
                window.keys.as_deref(),
                ui,
            )
        });
        sections.push(contribution_section(tr("Tool Windows"), rows, ui));
    }
    if !manifest.menus.is_empty() {
        let rows = manifest.menus.iter().filter_map(|menu| {
            let command = manifest.command(&menu.command)?;
            let title = translate(&command.title);
            let text = match menu.location {
                MenuLocation::Editor => trf("Editor menu: {0}", &[&title]),
                MenuLocation::Tree => trf("Project tree menu: {0}", &[&title]),
                MenuLocation::Tab => trf("Tab menu: {0}", &[&title]),
            };
            Some(contribution_row(IconName::More, text, None, ui))
        });
        sections.push(contribution_section(tr("Context Menus"), rows, ui));
    }
    if !manifest.status_items.is_empty() {
        let count = manifest.status_items.len();
        sections.push(contribution_section(
            tr("Status Bar"),
            std::iter::once(contribution_row(
                IconName::Info,
                trn(count, "{n} item", "{n} items"),
                None,
                ui,
            )),
            ui,
        ));
    }
    if !manifest.languages.is_empty() {
        let rows = manifest.languages.iter().map(|language| {
            let mut files: Vec<String> = language
                .extensions
                .iter()
                .map(|extension| format!(".{extension}"))
                .collect();
            files.extend(language.file_names.iter().cloned());
            files.extend(language.file_patterns.iter().cloned());
            let grammar = match manifest
                .grammar(&language.grammar)
                .map(|grammar| &grammar.source)
            {
                Some(GrammarSourceSpec::Builtin(_)) => tr("grammar built into Flux"),
                Some(GrammarSourceSpec::Wasm { .. }) => tr("WebAssembly grammar"),
                None => "",
            };
            let mut text = translate(&language.name);
            if !files.is_empty() {
                text = format!("{text} · {}", files.join(", "));
            }
            if !grammar.is_empty() {
                text = format!("{text} · {grammar}");
            }
            contribution_row(IconName::File, text, None, ui)
        });
        sections.push(contribution_section(tr("Languages"), rows, ui));
    }
    if !manifest.language_servers.is_empty() {
        let rows = manifest.language_servers.iter().map(|server| {
            let how = match &server.install {
                None => tr("uses the one on this Mac").to_string(),
                Some(install) => install_label(install),
            };
            contribution_row(
                IconName::Command,
                format!("{} · {how}", server.id),
                None,
                ui,
            )
        });
        sections.push(contribution_section(tr("Language Servers"), rows, ui));
    }
    if !manifest.themes.is_empty() {
        let rows: Vec<Div> = if names.themes.is_empty() {
            manifest
                .themes
                .iter()
                .map(|theme| contribution_row(IconName::Palette, theme.file.clone(), None, ui))
                .collect()
        } else {
            names
                .themes
                .iter()
                .map(|(name, appearance)| {
                    let appearance = if appearance == "light" {
                        tr("Light")
                    } else {
                        tr("Dark")
                    };
                    contribution_row(
                        IconName::Palette,
                        format!("{name} · {appearance}"),
                        None,
                        ui,
                    )
                })
                .collect()
        };
        sections.push(contribution_section(tr("Color Themes"), rows, ui));
    }
    if !manifest.icon_themes.is_empty() {
        let rows: Vec<Div> = if names.icon_themes.is_empty() {
            manifest
                .icon_themes
                .iter()
                .map(|icons| contribution_row(IconName::Folder, icons.file.clone(), None, ui))
                .collect()
        } else {
            names
                .icon_themes
                .iter()
                .map(|name| contribution_row(IconName::Folder, name.clone(), None, ui))
                .collect()
        };
        sections.push(contribution_section(tr("Icon Sets"), rows, ui));
    }
    if !names.problems.is_empty() {
        let rows = names.problems.into_iter().map(|problem| {
            div()
                .flex()
                .items_start()
                .gap_2p5()
                .px_2()
                .py_1()
                .rounded(px(ui::RADIUS_SM))
                .child(
                    div()
                        .pt(px(2.))
                        .child(icon(IconName::Error, ui.error).size(px(13.))),
                )
                .child(div().flex_1().min_w_0().text_color(ui.error).child(problem))
        });
        sections.push(contribution_section(tr("Problems"), rows, ui));
    }
    sections
}

/// The names [`contribution_sections`] can't read from the manifest: the themes and icon sets (from
/// their files), and the problems of reading the contributions.
#[derive(Default)]
pub(crate) struct ContributionNames {
    /// (name, "dark" | "light").
    pub themes: Vec<(String, String)>,
    pub icon_themes: Vec<String>,
    pub problems: Vec<String>,
}

/// The sections of the Contributions tab, or a word that there are none.
pub(crate) fn contributions_list(sections: Vec<AnyElement>, ui: UiColors) -> Div {
    if sections.is_empty() {
        return div()
            .text_color(ui.dim)
            .child(tr("The plugin adds nothing to the window."));
    }
    div().flex().flex_col().gap_4().children(sections)
}

/// How Flux installs a language server, in a few words.
fn install_label(install: &InstallSpec) -> String {
    match install {
        InstallSpec::Npm { packages, .. } => trf("installs with npm: {0}", &[&packages.join(", ")]),
        InstallSpec::GitHub { repo, .. } => trf("installs from GitHub: {0}", &[repo]),
        InstallSpec::Go { package, .. } => trf("installs with go install: {0}", &[package]),
        InstallSpec::Rustup { component, .. } => trf("installs with rustup: {0}", &[component]),
    }
}

/// A group of the Contributions tab: a label over its rows.
fn contribution_section(
    label: &'static str,
    rows: impl IntoIterator<Item = Div>,
    ui: UiColors,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().pb_0p5().child(ui::section_label(label, ui)))
        .children(rows)
        .into_any_element()
}

/// A row of the Contributions tab: what it is, and its default shortcut.
fn contribution_row(
    name: IconName,
    text: impl Into<SharedString>,
    keys: Option<&str>,
    ui: UiColors,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2p5()
        .px_2()
        .py_1()
        .rounded(px(ui::RADIUS_SM))
        .child(icon(name, ui.dim).size(px(13.)))
        .child(div().flex_1().min_w_0().truncate().child(text.into()))
        .children(keys.and_then(keys_label).map(|label| ui::keys(&label, ui)))
}

/// A shortcut of a manifest in gpui's notation ("alt-cmd-shift-t", "cmd-k cmd-s") as the
/// palette shows it ("⌥⇧⌘T", "⌘K ⌘S"; in the system's keys, `keymap::system_keys`); none when it
/// doesn't parse.
fn keys_label(keys: &str) -> Option<String> {
    crate::keymap::system_keys(keys)
        .split_whitespace()
        .map(|part| {
            Keystroke::parse(part)
                .ok()
                .map(|keystroke| keystroke_label(&keystroke.modifiers, &keystroke.key))
        })
        .collect::<Option<Vec<_>>>()
        .filter(|parts| !parts.is_empty())
        .map(|parts| parts.join(" "))
}

/// A line of the log: the time, the level, the text.
fn log_line(line: &LogLine, ui: UiColors) -> AnyElement {
    let (level, color) = match line.level {
        Level::Debug => ("DEBUG", ui.dim),
        Level::Info => ("INFO", ui.text_muted),
        Level::Warn => ("WARN", ui.warning),
        Level::Error => ("ERROR", ui.error),
    };
    div()
        .h(px(LOG_LINE_HEIGHT))
        .flex()
        .items_center()
        .gap_2()
        .font_family(theme::code_font())
        .text_size(px(theme::TEXT_XS + 1.))
        .whitespace_nowrap()
        .child(div().flex_none().text_color(ui.dim).child(clock(line.time)))
        .child(div().flex_none().w(px(40.)).text_color(color).child(level))
        .child(
            div()
                .min_w_0()
                .text_color(if line.level == Level::Error {
                    ui.error
                } else {
                    ui.foreground
                })
                .child(line.text.clone()),
        )
        .into_any_element()
}

/// "14:03:27" in the local time zone.
fn clock(time: SystemTime) -> String {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64);
    let local = (seconds + crate::git::log::local_offset(seconds)).rem_euclid(86_400);
    format!(
        "{:02}:{:02}:{:02}",
        local / 3600,
        local % 3600 / 60,
        local % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_plugin::registry::PluginFiles;

    fn candidate(manifest: &str, kind: CandidateKind) -> Candidate {
        let manifest = Manifest::parse(manifest).unwrap();
        Candidate {
            entry: PluginEntry {
                manifest,
                files: PluginFiles::Embedded(&[]),
                source: PluginSource::Installed,
                locales: Default::default(),
                problem: None,
            },
            path: PathBuf::from("/tmp/hello"),
            kind,
        }
    }

    #[test]
    fn the_service_helpers_and_tools_read_in_plain_words() {
        let platform = flux_plugin::manifest::helper_platform().unwrap_or("macos-aarch64");
        let manifest = Manifest::parse(&format!(
            "id = \"someone.chat\"\nname = \"Chat\"\nversion = \"1.0.0\"\napi = \"0.5\"\n\
             service = true\n\n[[helpers]]\nname = \"chat-helper\"\n\
             [helpers.platforms.{platform}]\nurl = \"https://github.com/someone/chat/x.gz\"\n\
             sha256 = \"{}\"\n\n[[tools]]\nname = \"read_chat\"\ntitle = \"Read a chat\"\n\
             description = \"Reads.\"\n\n[[tools]]\nname = \"reply\"\ntitle = \"Reply\"\n\
             description = \"Replies.\"\nwrite = true\n",
            "a".repeat(64)
        ))
        .unwrap();
        let lines: Vec<(String, bool)> = manifest_lines(&manifest, &|text| text.to_string())
            .into_iter()
            .map(|line| (line.text, line.broad))
            .collect();
        let expected = |text: &str, broad| (text.to_string(), broad);
        if flux_plugin::manifest::helper_platform().is_some() {
            assert_eq!(
                lines[0],
                expected(
                    "Download and run its own program chat-helper (github.com)",
                    true
                )
            );
        }
        let rest = &lines[lines.len() - 3..];
        assert_eq!(
            rest,
            [
                expected("Keep working in the background while Flux is open", false),
                expected("Give agents tools: Read a chat", false),
                expected("Give agents tools that ask you before acting: Reply", false),
            ]
        );
    }

    const HELLO: &str = r#"
id = "someone.hello"
name = "Hello"
version = "1.2.0"
api = "0.2"
authors = ["Someone", "Another"]
"#;

    #[test]
    fn the_question_lists_who_and_what() {
        let plain = install_question(&candidate(HELLO, CandidateKind::Archive));
        assert_eq!(plain.title.as_ref(), "Install “Hello” 1.2.0?");
        let message = plain.message.unwrap();
        assert!(message.contains("By Someone, Another"));
        assert!(message.contains("no special permissions"));
        assert!(!message.contains("under development"));

        let reads = format!("{HELLO}\n[permissions]\nproject = \"read\"\n");
        let dev = install_question(&candidate(&reads, CandidateKind::Folder));
        let message = dev.message.clone().unwrap();
        assert!(message.ends_with("will be able to:"));
        assert!(message.contains("under development"));
        assert_eq!(dev.points.len(), 1);
        assert_eq!(
            dev.points[0].text.as_ref(),
            "Read and search the files of the project"
        );
        assert!(!dev.points[0].warning);
        assert_eq!(dev.level, gpui::PromptLevel::Info);
        assert_eq!(dev.buttons[INSTALL].label.as_ref(), "Install");
    }

    fn lines(permissions: &str) -> Vec<(String, bool)> {
        let manifest =
            Manifest::parse(&format!("{HELLO}\n[permissions]\n{permissions}\n")).unwrap();
        permission_lines(&manifest.permissions)
            .into_iter()
            .map(|line| (line.text, line.broad))
            .collect()
    }

    #[test]
    fn permissions_read_in_plain_words() {
        // Worded for the system: Windows says "this computer".
        let server = if cfg!(windows) {
            "Accept connections from programs on this computer"
        } else {
            "Accept connections from programs on this Mac"
        };
        assert_eq!(
            lines(
                "project = \"write\"\nnetwork = [\"api.tracker.yandex.net\", \"*.yandex.ru\"]\n\
                 server = true\nprocesses = [\"git\", \"gh\"]\n\
                 folders = [{ path = \"~/.config/gh\" }, { path = \"/tmp/x\", access = \"write\" }]"
            ),
            [
                (
                    "Read, search and change the files of the project".into(),
                    false
                ),
                (
                    "Connect to api.tracker.yandex.net, *.yandex.ru".into(),
                    false
                ),
                (server.into(), false),
                ("Run programs: git, gh".into(), false),
                ("Read the folder ~/.config/gh".into(), false),
                ("Read and change the folder /tmp/x".into(), false),
            ]
        );
    }

    #[test]
    fn broad_permissions_are_marked() {
        assert_eq!(
            lines(
                "network = [\"api.github.com\", \"*\"]\nprocesses = [\"*\"]\nterminal = true\n\
                 claude = true"
            ),
            [
                ("Connect to any server on the internet".into(), true),
                ("Run any program with your rights".into(), true),
                ("Open terminals and type commands into them".into(), true),
                ("Open agent sessions with its own requests".into(), true),
            ]
        );
        // A shell runs anything; so does a whole home folder.
        assert_eq!(
            lines(
                "processes = [\"git\", \"bash\"]\nfolders = [{ path = \"~\", access = \"write\" }]"
            ),
            [
                ("Run programs: git, bash".into(), true),
                ("Read and change the folder ~".into(), true),
            ]
        );
        let broad = format!("{HELLO}\n[permissions]\nterminal = true\n");
        let question = install_question(&candidate(&broad, CandidateKind::Archive));
        assert_eq!(question.level, gpui::PromptLevel::Warning);
        assert!(question.points[0].warning);
    }

    #[test]
    fn shortcuts_read_as_the_palette_shows_them() {
        // The system's keys: a manifest names macOS keys.
        let on = |mac, windows| match crate::keymap::KeyOs::current() {
            crate::keymap::KeyOs::Mac => Some(mac),
            crate::keymap::KeyOs::Windows => Some(windows),
        };
        assert_eq!(
            keys_label("alt-cmd-shift-t").as_deref(),
            on("⌥⇧⌘T", "Ctrl+Alt+Shift+T")
        );
        assert_eq!(
            keys_label("cmd-k cmd-s").as_deref(),
            on("⌘K ⌘S", "Ctrl+K Ctrl+S")
        );
        assert_eq!(keys_label(""), None);
    }

    #[test]
    fn search_finds_names_ids_and_authors() {
        let entry = candidate(HELLO, CandidateKind::Archive).entry;
        let shown = Shown {
            id: "someone.hello".into(),
            entry: Arc::new(entry),
            status: PluginStatus::Disabled,
            log: PluginLog::memory(),
        };
        assert!(shown.matches(""));
        assert!(shown.matches("hel"));
        assert!(shown.matches("SOMEONE.H"));
        assert!(shown.matches("another"));
        assert!(!shown.matches("todo"));
        assert!(!shown.on());
    }
}
