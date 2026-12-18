//! Settings (⌘, or the gear at the bottom of the launchpad): an overlay window with sections on the
//! left.
//! - System Settings (part 10.1): reopening the projects on startup, and where another project
//!   opens — a new window, this one, or ask (JetBrains: Appearance & Behavior → System Settings).
//! - Updates (part 10.8): this version and its channel, Check Now, checking by itself, the channel
//!   ([`crate::app::update_settings`]).
//! - Editor (part 10.5): soft wraps ([`crate::editor::settings`]).
//! - Language Servers: automatic installation on or off, and every server Flux knows with where it
//!   comes from; those Flux installed can be updated and deleted, missing ones installed. Each can
//!   be turned off, and "Configure…" opens its key in `settings.json` (part 10.5,
//!   [`crate::editor::lsp::settings`]).
//! - Version Control: how Update Project (⌘T) brings incoming commits into the current branch —
//!   merge, rebase, or ask every time (the question's "Don't show again" sets it).
//! - Notifications: Do Not Disturb, and for every group (plugins' too) how its notifications show —
//!   a card, a sticky card, the journal only, or nothing (JetBrains: Settings → Notifications).
//! - Plugins: the plugin manager ([`crate::plugins::manager`]); under it, a page of every plugin that
//!   is on and has settings ([`crate::plugins::settings`]).
//! - Claude Code: on or off, the country check (part «Флаг страны»: the switch, the blocked
//!   countries, where the network sees this Mac now — [`crate::base::region_guard`]), the `claude`
//!   executable (found or chosen), its version and account, the defaults of new sessions, the
//!   chat's switches, more arguments for the CLI.
//! - About: the version with the commit it is built from, macOS and the computer, the license, the
//!   developer, the source code; Report a Bug… and Copy — the facts for a report, as JetBrains' Copy
//!   and Close (part 10.6, [`crate::app::feedback`]). «About Flux» in the app menu ([`About`]) opens
//!   Settings on this section.
//! - Memory (release 0.9.0), after About: the memory report and the status bar's memory
//!   ([`crate::app::memory_settings`]); Help → Memory Report opens Settings on it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use flux_lsp::config::ServerConfig;
use flux_lsp::install::{self, Source};
use flux_platform::paths::tilde;
use futures::StreamExt;
use futures::channel::mpsc;
use gpui::{
    AnyElement, App, AppContext as _, BoxShadow, ClipboardItem, Context, DismissEvent, Div, Entity,
    EventEmitter, FocusHandle, Focusable, FontWeight, KeyBinding, PathPromptOptions, Render,
    ScrollHandle, SharedString, Subscription, Task, WeakEntity, Window, actions, div, img,
    linear_color_stop, linear_gradient, point, prelude::*, px, svg,
};

use crate::agents::{self, ClaudeStore, CliState, region_status};
use crate::app::feedback;
use crate::app::memory_settings::{MemorySettingsPage, ShowMemoryReport};
use crate::app::update_settings::UpdatesSettingsPage;
use crate::base::components as ui;
use crate::base::icons::{self, IconName, file_icon, icon};
use crate::base::input::{InputEvent, TextInput};
use crate::base::motion::{self, TransitionExt};
use crate::base::notification_center::{self, Display};
use crate::base::region_guard::{self, Verdict};
use crate::base::settings::{self, OpenProjectIn, UpdatePreference};
use crate::base::theme::{self, Theme, UiColors};
use crate::editor::lsp::{self, LspStore};
use crate::editor::settings::EditorSettingsPage;
use crate::frame::appearance_settings::{AppearancePage, Page};
use crate::i18n::{tr, trf};
use crate::plugins::manager::{PluginManager, PluginManagerEvent};
use crate::plugins::settings::PluginSettingsPage;
use crate::plugins::{PluginStatus, PluginStore};
use crate::workspace::Workspace;

actions!(settings, [Toggle, Dismiss, About]);

/// The window's size; a small Flux window gets a smaller one, with a margin around it. The height
/// fits the sidebar's 20 rows; more scroll.
const WIDTH: f32 = 880.;
const HEIGHT: f32 = 700.;
/// The margin between Settings and the sides of a small window (the height — `ui::dialog_height`).
const WINDOW_MARGIN: f32 = 16.;
const SIDEBAR_WIDTH: f32 = 180.;
/// The sidebar's rows: their height, the gap between them and the sidebar's padding — the selection
/// glides to the place they make. The rows never shrink: when they don't fit, the sidebar scrolls.
const SIDEBAR_ROW_HEIGHT: f32 = 30.;
const SIDEBAR_ROW_GAP: f32 = 2.;
const SIDEBAR_PADDING: f32 = 8.;
/// A page coming in rises from this far below as it fades in.
const PAGE_RISE: f32 = 8.;
/// About: the logo tile and the column of row labels.
const ABOUT_LOGO_SIZE: f32 = 64.;
const ABOUT_LABEL_WIDTH: f32 = 120.;
/// Agents → Country Check: "checked 5 s ago" counts on this often while the page shows.
const CLOCK_TICK: Duration = Duration::from_secs(1);
/// An agent's proxy address is saved this long after the typing stops: each saved address is a
/// route with its own country check, and a half-typed one fails it (and stops the agent).
const PROXY_COMMIT_DELAY: Duration = Duration::from_millis(1500);

/// The developer and the repository, for About.
const DEVELOPER: &str = "Egor Ageev";
const REPOSITORY: &str = "github.com/egor4geev/flux";

pub fn init(cx: &mut App) {
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-,", Toggle, Some("Workspace")),
            KeyBinding::new("escape", Dismiss, Some("Settings")),
        ],
    );
    // Open Settings switch to About themselves (they have focus); otherwise the action reaches the
    // app, and the active window opens them on About.
    cx.on_action(|_: &About, cx| open_in_active_window(Section::About, cx));
    cx.on_action(|_: &ShowMemoryReport, cx| open_in_active_window(Section::Memory, cx));
}

/// A section of Settings, listed on the left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Section {
    /// Appearance (stage 8.3), first: its pages are listed under it.
    Theme,
    /// The look of the window and its scale (part 10.4).
    Interface,
    FileIcons,
    Language,
    /// System Settings: how projects open (part 10.1).
    System,
    /// Updates of Flux (part 10.8).
    Updates,
    /// Soft wraps (part 10.5).
    Editor,
    LanguageServers,
    VersionControl,
    Notifications,
    /// The plugin manager.
    Plugins,
    /// A plugin's settings, by its id: listed under Plugins while the plugin is on.
    Plugin(SharedString),
    /// Claude Code: the chat and the CLI.
    Claude,
    About,
    /// The memory report (release 0.9.0), after About.
    Memory,
}

impl Section {
    /// The pages of Appearance, listed under it.
    const APPEARANCE: [Section; 4] = [
        Section::Theme,
        Section::Interface,
        Section::FileIcons,
        Section::Language,
    ];

    /// The sections above the plugins' pages; About goes after them.
    const BUILT_IN: [Section; 8] = [
        Section::System,
        Section::Updates,
        Section::Editor,
        Section::LanguageServers,
        Section::VersionControl,
        Section::Notifications,
        Section::Claude,
        Section::Plugins,
    ];

    fn label(&self) -> &'static str {
        match self {
            Section::Theme => tr("Theme"),
            Section::Interface => tr("Interface"),
            Section::FileIcons => tr("File Icons"),
            Section::Language => tr("Language"),
            Section::System => tr("System Settings"),
            Section::Updates => tr("Updates"),
            Section::Editor => tr("Editor"),
            Section::LanguageServers => tr("Language Servers"),
            Section::VersionControl => tr("Version Control"),
            Section::Notifications => tr("Notifications"),
            Section::Plugins | Section::Plugin(_) => tr("Plugins"),
            Section::Claude => tr("Agents"),
            Section::About => tr("About"),
            Section::Memory => tr("Memory"),
        }
    }

    fn icon(&self) -> IconName {
        match self {
            Section::Theme | Section::Interface | Section::FileIcons | Section::Language => {
                IconName::Palette
            }
            Section::System => IconName::Settings,
            Section::Updates => IconName::Update,
            Section::Editor => IconName::Pencil,
            Section::LanguageServers => IconName::Command,
            Section::VersionControl => IconName::Branch,
            Section::Notifications => IconName::Bell,
            Section::Plugins | Section::Plugin(_) => IconName::Puzzle,
            Section::Claude => IconName::Agents,
            Section::About => IconName::Info,
            Section::Memory => IconName::Gauge,
        }
    }

    /// The page of Appearance this section shows.
    fn appearance_page(&self) -> Option<Page> {
        match self {
            Section::Theme => Some(Page::Theme),
            Section::Interface => Some(Page::Interface),
            Section::FileIcons => Some(Page::FileIcons),
            Section::Language => Some(Page::Language),
            _ => None,
        }
    }

    /// A stable key: the element ids of the sidebar.
    fn key(&self) -> SharedString {
        match self {
            Section::Theme => "theme".into(),
            Section::Interface => "interface".into(),
            Section::FileIcons => "file-icons".into(),
            Section::Language => "language".into(),
            Section::System => "system".into(),
            Section::Updates => "updates".into(),
            Section::Editor => "editor".into(),
            Section::LanguageServers => "language-servers".into(),
            Section::VersionControl => "version-control".into(),
            Section::Notifications => "notifications".into(),
            Section::Plugins => "plugins".into(),
            Section::Plugin(id) => format!("plugin-{id}").into(),
            Section::Claude => "claude".into(),
            Section::About => "about".into(),
            Section::Memory => "memory".into(),
        }
    }
}

/// Opens Settings, or closes them if open (the gear, ⌘,).
pub fn toggle(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    #[cfg(feature = "scenario")]
    let section = scenario_section().unwrap_or(Section::Theme);
    #[cfg(not(feature = "scenario"))]
    let section = Section::Theme;
    show(workspace, section, None, window, cx, false);
}

/// Opens Settings on a section; open ones are replaced.
pub fn open(
    workspace: &mut Workspace,
    section: Section,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    show(workspace, section, None, window, cx, true);
}

/// Opens Settings on Plugins with the plugin `id` selected: after it is installed, from a
/// notification about it.
pub fn open_plugin(
    workspace: &mut Workspace,
    id: SharedString,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    show(workspace, Section::Plugins, Some(id), window, cx, true);
}

/// Opens Settings (replacing open ones when `replace`, toggling them otherwise).
fn show(
    workspace: &mut Workspace,
    section: Section,
    plugin: Option<SharedString>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
    replace: bool,
) {
    if replace && is_open(workspace) {
        workspace.dismiss_modal(window, cx);
    }
    let handles = Handles {
        lsp: workspace.lsp.downgrade(),
        workspace: cx.weak_entity(),
        plugins: workspace.plugins.clone(),
        claude: workspace.claude.clone(),
    };
    workspace.toggle_dialog(window, cx, move |window, cx| {
        SettingsView::new(handles, section, plugin, window, cx)
    });
}

/// What Settings work with: the window's language servers and plugins, and the window itself
/// (the plugin manager's install flow).
struct Handles {
    lsp: WeakEntity<LspStore>,
    workspace: WeakEntity<Workspace>,
    plugins: Entity<PluginStore>,
    /// The window's Claude Code: the CLI found, its version and account.
    claude: Entity<ClaudeStore>,
}

/// With the `scenario` feature, `FLUX_SCENARIO_SETTINGS=plugins` (or `plugin:<id>`, `system`…)
/// opens Settings on that section: a scenario can't click the sidebar.
#[cfg(feature = "scenario")]
fn scenario_section() -> Option<Section> {
    let section = std::env::var("FLUX_SCENARIO_SETTINGS").ok()?;
    Some(match section.as_str() {
        "theme" => Section::Theme,
        "interface" => Section::Interface,
        "file-icons" => Section::FileIcons,
        "language" => Section::Language,
        "system" => Section::System,
        "updates" => Section::Updates,
        "editor" => Section::Editor,
        "language-servers" => Section::LanguageServers,
        "plugins" => Section::Plugins,
        "notifications" => Section::Notifications,
        "version-control" => Section::VersionControl,
        "claude" | "agents" => Section::Claude,
        "about" => Section::About,
        "memory" => Section::Memory,
        other => Section::Plugin(other.strip_prefix("plugin:")?.to_string().into()),
    })
}

/// «About Flux» (or Help → Memory Report) with Settings closed (or without focus in them): the
/// active window opens them on the section — or the first window, when none is active (all of them
/// minimized). The action arrives while that window is being updated, so the window is updated
/// after.
fn open_in_active_window(section: Section, cx: &mut App) {
    let window = cx
        .active_window()
        .into_iter()
        .chain(cx.windows())
        .find_map(|window| window.downcast::<Workspace>());
    let Some(window) = window else {
        return;
    };
    cx.defer(move |cx| {
        window
            .update(cx, |workspace, window, cx| {
                open(workspace, section, window, cx)
            })
            .ok();
    });
}

pub struct SettingsView {
    focus_handle: FocusHandle,
    section: Section,
    /// The sidebar, when its rows don't fit (a small window, many plugins' pages): the row chosen
    /// comes into view.
    sidebar_scroll: ScrollHandle,
    /// The sidebar's row to bring into view once the sidebar is laid out: before its first frame
    /// the scroll doesn't know its size and drops the request.
    reveal: Option<usize>,
    /// The window's language servers: restarted after an install or update, stopped on delete.
    store: WeakEntity<LspStore>,
    /// The window's plugins: the manager and the plugins' pages follow them.
    plugins: Entity<PluginStore>,
    workspace: WeakEntity<Workspace>,
    /// The Plugins page, made when first shown.
    manager: Option<Entity<PluginManager>>,
    /// The plugin selected on the Plugins page when it is first shown.
    initial_plugin: Option<SharedString>,
    /// The pages of the plugins' settings, made when first shown, by plugin id.
    plugin_pages: HashMap<SharedString, Entity<PluginSettingsPage>>,
    /// The pages of Appearance, made when first shown.
    appearance: Option<Entity<AppearancePage>>,
    /// Settings → Editor (part 10.5), made when first shown.
    editor: Option<Entity<EditorSettingsPage>>,
    /// Settings → Updates (part 10.8), made when first shown.
    updates: Option<Entity<UpdatesSettingsPage>>,
    /// Settings → Memory (release 0.9.0), made when first shown; it refreshes only while shown.
    memory: Option<Entity<MemorySettingsPage>>,
    servers: Vec<ServerRow>,
    /// Operations in progress or failed, by server name.
    jobs: HashMap<String, Job>,
    /// The user's settings of servers the rows were made with (`lsp` in `settings.json`).
    user_servers: serde_json::Map<String, serde_json::Value>,
    /// The window's agents store.
    claude: Entity<ClaudeStore>,
    /// Currently drilled-in agent ID inside Settings → Agents (`None` = Agents overview).
    selected_agent: Option<String>,
    /// Selected agent's additional CLI arguments, as the user types them.
    claude_args: Entity<TextInput>,
    /// Selected agent's blocked countries, as the user types them.
    countries: Entity<TextInput>,
    /// Selected agent's custom proxy URL, as the user types it.
    agent_proxy: Entity<TextInput>,
    /// The agent whose page shows the proxy field while no address is saved yet (the custom pill
    /// chosen, the field empty or not an address).
    custom_proxy_for: Option<String>,
    /// Saves the typed proxy address after a pause ([`PROXY_COMMIT_DELAY`]).
    proxy_commit: Option<Task<()>>,
    /// When About → Copy was last clicked: it says «Copied» for a moment.
    about_copied: ui::Copied,
    /// Where the segments of each segmented choice were drawn — a notification group's display, a
    /// default of Claude's new sessions — by the group's key or the choice's id: the chosen one's
    /// pill glides between them.
    display_choices: RefCell<HashMap<String, Rc<ui::Segments>>>,
    _tasks: Vec<Task<()>>,
    /// Redraws Claude Code's page every second: when the country was checked.
    _clock: Task<()>,
    _subscriptions: Vec<Subscription>,
}

struct ServerRow {
    config: ServerConfig,
    /// As the user set it up (`lsp.<server>` in `settings.json`): their own command is the one
    /// looked for; `None` — turned off.
    effective: Option<ServerConfig>,
    /// The language plugin that brings it, by its name in the interface language.
    plugin: SharedString,
    /// Where it comes from; `None` until the background check is done.
    source: Option<Source>,
    /// Whether Flux can install it here.
    installable: Result<(), String>,
}

#[derive(Debug, Clone)]
enum Job {
    Working {
        what: Operation,
        progress: Option<install::Progress>,
    },
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Operation {
    Install,
    Update,
    Delete,
}

impl EventEmitter<DismissEvent> for SettingsView {}

impl Focusable for SettingsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl SettingsView {
    fn new(
        handles: Handles,
        section: Section,
        plugin: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let servers = server_rows(&handles.plugins, cx);
        let claude_args = cx.new(|cx| {
            let mut input = TextInput::new("--add-dir ../shared", cx).code();
            input.set_text(&settings::claude(cx).extra_args.join(" "), cx);
            input
        });
        let countries = cx.new(|cx| {
            let mut input = TextInput::new("RU, BY", cx);
            input.set_text(&settings::claude(cx).blocked_countries.join(", "), cx);
            input
        });
        let agent_proxy = cx.new(|cx| TextInput::new("http://127.0.0.1:7890", cx).code());
        // A plugin turned off takes its page with it.
        let mut subscriptions = vec![
            cx.observe(&handles.plugins, |this, _, cx| {
                if let Section::Plugin(id) = &this.section
                    && !this.plugin_pages_listed(cx).contains(id)
                {
                    this.section = Section::Plugins;
                }
                cx.notify()
            }),
            cx.observe(&handles.claude, |_, _, cx| cx.notify()),
            // Language plugins turned on or off, installed, removed: other servers.
            cx.observe_global::<crate::base::contributions::Contributions>(|this, cx| {
                this.servers_changed(cx)
            }),
            // A server turned off or given its own command (`settings.json`, the switches).
            cx.observe_global::<settings::Settings>(|this, cx| {
                if settings::lsp(cx) != this.user_servers {
                    this.servers_changed(cx)
                }
            }),
            cx.subscribe(&claude_args, |this, input, _: &InputEvent, cx| {
                let Some(agent_id) = this.selected_agent.clone() else {
                    return;
                };
                let args = input.read(cx).text();
                let args: Vec<String> = args.split_whitespace().map(str::to_string).collect();
                settings::update_agent_config(&agent_id, cx, |cfg| cfg.extra_args = args);
                this.claude.update(cx, |_, cx| cx.notify());
            }),
            // A typo doesn't change the list: it stays as it was until every word is a code (a
            // half-typed code would unblock a country for a moment).
            cx.subscribe(&countries, |this, input, _: &InputEvent, cx| {
                let Some(agent_id) = this.selected_agent.clone() else {
                    return;
                };
                let text = input.read(cx).text();
                if flux_agent::region::invalid_codes(&text).is_empty() {
                    let codes = flux_agent::region::parse_codes(&text);
                    if codes != settings::agent_config(&agent_id, cx).blocked_countries {
                        settings::update_agent_config(&agent_id, cx, |cfg| {
                            cfg.blocked_countries = codes
                        });
                    }
                }
                cx.notify();
            }),
            cx.subscribe(&agent_proxy, |this, _, _: &InputEvent, cx| {
                this.proxy_commit = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(PROXY_COMMIT_DELAY).await;
                    this.update(cx, |this, cx| this.commit_agent_proxy(cx)).ok();
                }));
                cx.notify();
            }),
        ];
        if let Some(guard) = region_guard::global(cx) {
            subscriptions.push(cx.observe(&guard, |_, _, cx| cx.notify()));
        }
        // An answer that only refreshes the time doesn't notify: the clock redraws the page.
        let clock = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(CLOCK_TICK).await;
                let alive = this.update(cx, |this, cx| {
                    if this.section == Section::Claude
                        && region_guard::verdict(cx).checked_at().is_some()
                    {
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        });
        let mut view = Self {
            focus_handle: cx.focus_handle(),
            section: Section::Theme,
            sidebar_scroll: ScrollHandle::new(),
            reveal: None,
            store: handles.lsp,
            plugins: handles.plugins,
            workspace: handles.workspace,
            manager: None,
            initial_plugin: plugin,
            plugin_pages: HashMap::new(),
            appearance: None,
            editor: None,
            updates: None,
            memory: None,
            servers,
            jobs: HashMap::new(),
            user_servers: settings::lsp(cx),
            claude: handles.claude,
            selected_agent: None,
            claude_args,
            countries,
            agent_proxy,
            custom_proxy_for: None,
            proxy_commit: None,
            about_copied: ui::Copied::default(),
            display_choices: RefCell::default(),
            _tasks: Vec::new(),
            _clock: clock,
            _subscriptions: subscriptions,
        };
        view.refresh(cx);
        view.select(section, window, cx);
        view
    }

    /// Where each server comes from: file checks (and `rustup which`) in the background.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let configs: Vec<ServerConfig> = self
            .servers
            .iter()
            .map(|row| row.effective.clone().unwrap_or_else(|| row.config.clone()))
            .collect();
        let task = cx.spawn(async move |this, cx| {
            let found = cx
                .background_spawn(async move {
                    configs
                        .iter()
                        .map(|config| {
                            let found = (install::source(config), install::check(config));
                            (config.name.clone(), found)
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            this.update(cx, |this, cx| {
                // By name: the rows may have changed meanwhile (a language plugin installed).
                for (name, (source, installable)) in found {
                    if let Some(row) = this.servers.iter_mut().find(|row| row.config.name == name) {
                        row.source = Some(source);
                        row.installable = installable;
                    }
                }
                cx.notify();
            })
            .ok();
        });
        self._tasks.push(task);
    }

    /// The language plugins bring other servers: the rows follow (a row that stays keeps what is
    /// known about it), then where they come from is checked again.
    fn servers_changed(&mut self, cx: &mut Context<Self>) {
        self.user_servers = settings::lsp(cx);
        let mut rows = server_rows(&self.plugins, cx);
        for row in &mut rows {
            if let Some(known) = self
                .servers
                .iter()
                .find(|known| known.config == row.config && known.effective == row.effective)
            {
                row.source = known.source.clone();
                row.installable = known.installable.clone();
            }
        }
        self.servers = rows;
        self.refresh(cx);
        cx.notify();
    }

    fn set_auto_install(&mut self, on: bool, cx: &mut Context<Self>) {
        settings::set_auto_install_servers(on, cx);
        if on {
            self.store
                .update(cx, |store, cx| store.retry_not_installed(cx))
                .ok();
        }
        cx.notify();
    }

    /// Install, update, or delete in the background; then the window's servers follow.
    fn run(&mut self, index: usize, what: Operation, cx: &mut Context<Self>) {
        let config = self.servers[index].config.clone();
        let name = config.name.clone();
        if matches!(self.jobs.get(&name), Some(Job::Working { .. })) {
            return;
        }
        self.jobs.insert(
            name.clone(),
            Job::Working {
                what,
                progress: None,
            },
        );
        if what == Operation::Delete {
            // Not running from a deleted directory.
            self.store
                .update(cx, |store, cx| store.stop_named(&name, cx))
                .ok();
        }
        let (sender, mut receiver) = mpsc::unbounded();
        let work = cx.background_spawn(async move {
            let progress = move |progress: install::Progress| {
                sender.unbounded_send(progress).ok();
            };
            let cancel = AtomicBool::new(false);
            match what {
                Operation::Install => install::install(&config, &progress, &cancel),
                Operation::Update => install::update(&config, &progress, &cancel),
                Operation::Delete => install::uninstall(&config),
            }
        });
        let task = cx.spawn(async move |this, cx| {
            while let Some(mut progress) = receiver.next().await {
                while let Ok(newer) = receiver.try_recv() {
                    progress = newer;
                }
                let shown = this.update(cx, |this, cx| {
                    if let Some(Job::Working {
                        progress: shown, ..
                    }) = this.jobs.get_mut(&name)
                    {
                        *shown = Some(progress);
                        cx.notify();
                    }
                });
                if shown.is_err() {
                    return;
                }
            }
            let result = work.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.jobs.remove(&name);
                        if what != Operation::Delete {
                            this.store
                                .update(cx, |store, cx| store.restart_named(&name, cx))
                                .ok();
                        }
                    }
                    Err(reason) => {
                        this.jobs.insert(name.clone(), Job::Failed(reason));
                    }
                }
                this.refresh(cx);
                cx.notify();
            })
            .ok();
        });
        self._tasks.push(task);
        cx.notify();
    }

    fn render_server(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let row = &self.servers[index];
        let config = &row.config;
        let files = config
            .extensions
            .iter()
            .map(|extension| format!(".{extension}"))
            .chain(config.file_names.iter().cloned())
            .collect::<Vec<_>>()
            .join(" ");
        let languages = if files.is_empty() {
            row.plugin.to_string()
        } else {
            format!("{} · {files}", row.plugin)
        };
        let file = file_icon(
            &format!("x.{}", config.extensions.first().map_or("", String::as_str)),
            &ui,
        );
        let job = self.jobs.get(&config.name);
        let enabled = row.effective.is_some();
        let own_command = lsp::settings::own_command(&config.name, cx);
        // The user's settings change something (an empty key "Configure…" added doesn't).
        let custom = row
            .effective
            .as_ref()
            .is_some_and(|effective| effective != config);
        let (status, status_color): (String, _) = match (job, &row.source) {
            (None, _) if !enabled => (tr("Turned off: Flux doesn't start it").to_string(), ui.dim),
            (None, Some(Source::Missing)) if own_command.is_some() => (
                trf("Not found: {0}", &[&own_command.unwrap_or_default()]),
                ui.error,
            ),
            (Some(Job::Working { what, progress }), _) => {
                let mut text = match what {
                    Operation::Install => tr("Installing…").to_string(),
                    Operation::Update => tr("Updating…").to_string(),
                    Operation::Delete => tr("Deleting…").to_string(),
                };
                if let Some(fraction) = progress.as_ref().and_then(|progress| progress.fraction) {
                    text = format!("{text} {}%", (fraction.clamp(0., 1.) * 100.).round() as u32);
                }
                (text, ui.accent_text)
            }
            (Some(Job::Failed(reason)), _) => {
                let first = reason.lines().next().unwrap_or_default();
                (trf("Failed: {0}", &[&first]), ui.error)
            }
            (None, None) => (tr("Checking…").to_string(), ui.dim),
            (None, Some(Source::System(path))) => {
                (trf("On this Mac · {0}", &[&tilde(path)]), ui.text_muted)
            }
            (None, Some(Source::Flux { version })) => (
                match version {
                    Some(version) => trf("Installed by Flux · {0}", &[version]),
                    None => tr("Installed by Flux").to_string(),
                },
                ui.success,
            ),
            (None, Some(Source::Missing)) => match &row.installable {
                Ok(()) => (tr("Not installed").to_string(), ui.dim),
                Err(reason) => (
                    trf("Not installed: {0}", &[&lsp::install_reason(reason)]),
                    ui.dim,
                ),
            },
        };
        let idle = !matches!(job, Some(Job::Working { .. }));
        let buttons: Vec<gpui::AnyElement> = match &row.source {
            _ if !idle => Vec::new(),
            Some(Source::Flux { .. }) => vec![
                ui::text_button(("update", index), tr("Update"), false, ui)
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.run(index, Operation::Update, cx)),
                    )
                    .into_any_element(),
                ui::text_button(("delete", index), tr("Delete"), true, ui)
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.run(index, Operation::Delete, cx)),
                    )
                    .into_any_element(),
            ],
            Some(Source::Missing) if row.installable.is_ok() && enabled => vec![
                ui::text_button(("install", index), tr("Install"), false, ui)
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.run(index, Operation::Install, cx)),
                    )
                    .into_any_element(),
            ],
            _ => Vec::new(),
        };
        // Its key in `settings.json` (part 10.5), and on or off.
        let name = config.name.clone();
        let configure = ui::text_button(("configure", index), tr("Configure…"), false, ui)
            .on_click(
                cx.listener(move |this, _, window, cx| this.configure(name.clone(), window, cx)),
            );
        let name = config.name.clone();
        let switch = ui::switch(("server-on", index), enabled, ui)
            .tooltip(ui::tooltip(
                if enabled {
                    tr("Turn off")
                } else {
                    tr("Turn on")
                },
                None,
            ))
            .on_click(
                cx.listener(move |_, _, _, cx| lsp::settings::set_enabled(&name, !enabled, cx)),
            );
        let mark = if !enabled {
            Some(ui::badge(tr("Off"), ui.dim))
        } else if custom {
            Some(ui::badge(tr("Custom"), ui.accent_text))
        } else {
            None
        };
        div()
            // The id lets the hover fade.
            .id(("server-row", index))
            .flex()
            .items_center()
            .gap_3()
            .px_3()
            .py_2()
            .rounded(px(ui::RADIUS_MD))
            .hover(move |style| style.bg(ui.hover))
            .child(file.render().size(px(16.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap_2()
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .when(!enabled, |name| name.text_color(ui.text_muted))
                                    .child(config.name.clone()),
                            )
                            .children(mark)
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_XS))
                                    .text_color(ui.dim)
                                    .truncate()
                                    .child(languages),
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
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .children(buttons)
                    .child(configure)
                    .child(div().w(px(6.)))
                    .child(switch),
            )
    }

    /// "Configure…" of a server: Settings close, and `settings.json` opens in a tab at its key.
    fn configure(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(workspace) = self.workspace.upgrade() else {
            return;
        };
        cx.emit(DismissEvent);
        window.defer(cx, move |window, cx| {
            workspace.update(cx, |workspace, cx| {
                lsp::settings::configure(workspace, &name, window, cx)
            });
        });
    }

    /// "Open settings.json" (Language Servers): Settings close, the file opens in a tab.
    fn open_settings_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(workspace) = self.workspace.upgrade() else {
            return;
        };
        cx.emit(DismissEvent);
        window.defer(cx, move |window, cx| {
            workspace.update(cx, |workspace, cx| {
                crate::base::settings_file::open(workspace, None, window, cx)
            });
        });
    }
}

impl SettingsView {
    /// Shows a section; the Plugins page and the plugins' pages are made when first shown. The
    /// Plugins page puts the focus into its search field, as JetBrains IDEs do.
    fn select(&mut self, section: Section, window: &mut Window, cx: &mut Context<Self>) {
        // The plugin's page left: its blocks are out of sight (API 0.5).
        if let Section::Plugin(id) = &self.section
            && section != self.section
            && let Some(page) = self.plugin_pages.get(id)
        {
            page.update(cx, |page, cx| page.set_in_sight(false, cx));
        }
        if section == Section::Claude {
            self.selected_agent = None;
        }
        // The memory report refreshes only while it shows.
        if section != Section::Memory
            && let Some(page) = &self.memory
        {
            page.update(cx, |page, cx| page.set_shown(false, cx));
        }
        match &section {
            Section::Plugins => {
                let manager = self.manager(window, cx);
                if let Some(id) = self.initial_plugin.take() {
                    manager.update(cx, |manager, cx| manager.reveal(id, cx));
                }
                // The window's modal layer focuses Settings once they are made: the search takes
                // the focus after that.
                let manager = manager.downgrade();
                window.defer(cx, move |window, cx| {
                    manager
                        .update(cx, |manager, cx| manager.focus_search(window, cx))
                        .ok();
                });
            }
            Section::Plugin(id) => {
                if !self.plugin_pages.contains_key(id) {
                    let plugins = self.plugins.clone();
                    let id = id.clone();
                    let page =
                        cx.new(|cx| PluginSettingsPage::new(id.clone(), plugins, window, cx));
                    self.plugin_pages.insert(id, page);
                }
                if let Some(page) = self.plugin_pages.get(id) {
                    page.update(cx, |page, cx| page.set_in_sight(true, cx));
                }
                window.focus(&self.focus_handle);
            }
            Section::Theme | Section::Interface | Section::FileIcons | Section::Language => {
                let page = section.appearance_page().unwrap_or(Page::Theme);
                match &self.appearance {
                    Some(appearance) => {
                        appearance.update(cx, |appearance, cx| appearance.show(page, cx))
                    }
                    None => {
                        let appearance = cx.new(|cx| AppearancePage::new(page, window, cx));
                        self.appearance = Some(appearance);
                    }
                }
                if !self.focus_handle.is_focused(window) {
                    window.focus(&self.focus_handle);
                }
            }
            Section::Editor => {
                if self.editor.is_none() {
                    self.editor = Some(cx.new(|cx| EditorSettingsPage::new(window, cx)));
                }
                if !self.focus_handle.is_focused(window) {
                    window.focus(&self.focus_handle);
                }
            }
            Section::Updates => {
                if self.updates.is_none() {
                    self.updates = Some(cx.new(|cx| UpdatesSettingsPage::new(window, cx)));
                }
                if !self.focus_handle.is_focused(window) {
                    window.focus(&self.focus_handle);
                }
            }
            Section::Memory => {
                let page = self
                    .memory
                    .get_or_insert_with(|| cx.new(|cx| MemorySettingsPage::new(window, cx)))
                    .clone();
                page.update(cx, |page, cx| page.set_shown(true, cx));
                if !self.focus_handle.is_focused(window) {
                    window.focus(&self.focus_handle);
                }
            }
            _ => {
                // The focus leaves a field of the page that goes away (Esc must still close).
                if !self.focus_handle.is_focused(window) {
                    window.focus(&self.focus_handle);
                }
            }
        }
        self.section = section;
        // The row comes into view (About from the menu, a plugin's page from the Plugins page).
        self.reveal = self.sidebar_row(cx);
        cx.notify();
    }

    /// Settings closed: the plugin's page shown, its blocks are out of sight (API 0.5).
    pub(crate) fn closed(&mut self, cx: &mut Context<Self>) {
        if let Section::Plugin(id) = &self.section
            && let Some(page) = self.plugin_pages.get(id)
        {
            page.update(cx, |page, cx| page.set_in_sight(false, cx));
        }
        if let Some(page) = &self.memory {
            page.update(cx, |page, cx| page.set_shown(false, cx));
        }
    }

    /// The Plugins page: made once, then kept with its search and selection.
    fn manager(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<PluginManager> {
        if let Some(manager) = &self.manager {
            return manager.clone();
        }
        let plugins = self.plugins.clone();
        let workspace = self.workspace.clone();
        let manager = cx.new(|cx| PluginManager::new(plugins, workspace, window, cx));
        cx.subscribe_in(&manager, window, |this, _, event, window, cx| match event {
            PluginManagerEvent::OpenSettings(id) => {
                this.select(Section::Plugin(id.clone()), window, cx)
            }
        })
        .detach();
        self.manager = Some(manager.clone());
        manager
    }

    /// The plugins with a page under Plugins: on, and with settings in the manifest.
    fn plugin_pages_listed(&self, cx: &App) -> Vec<SharedString> {
        self.plugins
            .read(cx)
            .plugins()
            .iter()
            .filter(|plugin| plugin.entry.manifest.has_settings_page())
            .filter(|plugin| {
                !matches!(
                    plugin.status,
                    PluginStatus::Disabled | PluginStatus::Unavailable(_)
                )
            })
            .map(|plugin| SharedString::from(plugin.id().to_string()))
            .collect()
    }

    /// The open section's row among the sidebar's: the Appearance heading, its pages, the
    /// built-in sections, the plugins' pages, About.
    fn sidebar_row(&self, cx: &App) -> Option<usize> {
        let plugin_pages = self.plugin_pages_listed(cx);
        let first_plugin = 1 + Section::APPEARANCE.len() + Section::BUILT_IN.len();
        Section::APPEARANCE
            .iter()
            .position(|section| *section == self.section)
            .map(|index| 1 + index)
            .or_else(|| {
                let index = Section::BUILT_IN
                    .iter()
                    .position(|section| *section == self.section)?;
                Some(1 + Section::APPEARANCE.len() + index)
            })
            .or_else(|| {
                let Section::Plugin(id) = &self.section else {
                    return None;
                };
                let index = plugin_pages.iter().position(|page| page == id)?;
                Some(first_plugin + index)
            })
            .or_else(|| (self.section == Section::About).then(|| first_plugin + plugin_pages.len()))
            .or_else(|| {
                (self.section == Section::Memory).then(|| first_plugin + plugin_pages.len() + 1)
            })
    }

    /// The list of sections on the left; the open one is highlighted. The plugins' pages are
    /// indented under Plugins, as the settings tree of JetBrains IDEs, each with the plugin's icon.
    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let store = self.plugins.read(cx);
        let plugin_pages: Vec<(Section, SharedString, Option<SharedString>)> = self
            .plugin_pages_listed(cx)
            .into_iter()
            .filter_map(|id| {
                let plugin = store.plugin(&id)?;
                let manifest = &plugin.entry.manifest;
                let name = plugin.tr(&manifest.name).to_string();
                let icon = (manifest.icon.as_deref()).map(|file| icons::plugin_asset(&id, file));
                Some((Section::Plugin(id), SharedString::from(name), icon))
            })
            .collect();
        // A plugin's page shows its icon from the manifest (a puzzle piece without one) in the
        // icons' column, so its name lines up with the rest; the other nested pages have none.
        let row =
            |section: Section,
             label: SharedString,
             nested: bool,
             plugin_icon: Option<SharedString>,
             cx: &mut Context<Self>| {
                let selected = section == self.section;
                let icon_color = if selected { ui.accent_text } else { ui.dim };
                let with_icon = !nested || matches!(section, Section::Plugin(_));
                let icon_name = section.icon();
                div()
                    .id(SharedString::from(format!(
                        "settings-section-{}",
                        section.key()
                    )))
                    .flex_none()
                    .h(px(SIDEBAR_ROW_HEIGHT))
                    .px_2()
                    .when(nested && !with_icon, |row| row.pl(px(30.)))
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded(px(ui::RADIUS_SM))
                    .cursor_pointer()
                    .text_color(if selected {
                        ui.foreground
                    } else {
                        ui.text_muted
                    })
                    // The selection's backdrop is the sidebar's own, gliding from row to row.
                    .when(!selected, |row| {
                        row.hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.select(section.clone(), window, cx)
                    }))
                    .when(with_icon, |row| match plugin_icon {
                        Some(path) => row.child(
                            svg()
                                .path(path)
                                .flex_none()
                                .size(px(14.))
                                .text_color(icon_color),
                        ),
                        None => row.child(icon(icon_name, icon_color).flex_none().size(px(14.))),
                    })
                    .child(div().min_w_0().truncate().child(label))
            };
        // Appearance: a heading (it opens its first page) with its pages under it.
        let appearance_open = Section::APPEARANCE.contains(&self.section);
        let mut rows: Vec<AnyElement> = vec![
            div()
                .id("settings-section-appearance")
                .flex_none()
                .h(px(SIDEBAR_ROW_HEIGHT))
                .px_2()
                .flex()
                .items_center()
                .gap_2()
                .rounded(px(ui::RADIUS_SM))
                .cursor_pointer()
                .text_color(if appearance_open {
                    ui.foreground
                } else {
                    ui.text_muted
                })
                .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
                .on_click(
                    cx.listener(|this, _, window, cx| this.select(Section::Theme, window, cx)),
                )
                .child(
                    icon(
                        IconName::Palette,
                        if appearance_open {
                            ui.accent_text
                        } else {
                            ui.dim
                        },
                    )
                    .size(px(14.)),
                )
                .child(div().min_w_0().truncate().child(tr("Appearance")))
                .into_any_element(),
        ];
        let selected = self.sidebar_row(cx);
        rows.extend(Section::APPEARANCE.into_iter().map(|section| {
            let label = SharedString::from(section.label());
            row(section, label, true, None, cx).into_any_element()
        }));
        rows.extend(Section::BUILT_IN.into_iter().map(|section| {
            let label = SharedString::from(section.label());
            row(section, label, false, None, cx).into_any_element()
        }));
        rows.extend(
            plugin_pages.into_iter().map(|(section, label, icon)| {
                row(section, label, true, icon, cx).into_any_element()
            }),
        );
        rows.push(row(Section::About, tr("About").into(), false, None, cx).into_any_element());
        rows.push(row(Section::Memory, tr("Memory").into(), false, None, cx).into_any_element());
        // The selection's backdrop, under the rows: it glides to the row chosen (`motion::SMOOTH`).
        let highlight = selected.map(|index| {
            let top = SIDEBAR_PADDING + index as f32 * (SIDEBAR_ROW_HEIGHT + SIDEBAR_ROW_GAP);
            div()
                .absolute()
                .left(px(SIDEBAR_PADDING))
                .right(px(SIDEBAR_PADDING))
                .h(px(SIDEBAR_ROW_HEIGHT))
                .rounded(px(ui::RADIUS_SM))
                .bg(ui.list_selected)
                .with_transition(
                    "settings-selection",
                    top,
                    motion::SMOOTH,
                    |highlight, top| highlight.top(px(top)),
                )
        });
        // The rows keep their height: squeezed into a short sidebar, they left the backdrop below
        // its row (0.6.1). They scroll instead, the backdrop with them.
        div()
            .id("settings-sidebar")
            .flex_none()
            .relative()
            .w(px(SIDEBAR_WIDTH))
            .p(px(SIDEBAR_PADDING))
            .flex()
            .flex_col()
            .gap(px(SIDEBAR_ROW_GAP))
            .overflow_y_scroll()
            .track_scroll(&self.sidebar_scroll)
            .border_r_1()
            .border_color(ui.divider)
            .children(highlight)
            .children(rows)
    }

    fn render_language_servers(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let auto = settings::auto_install_servers(cx);
        let servers_dir = dirs_label();
        let rows: Vec<AnyElement> = (0..self.servers.len())
            .map(|index| self.render_server(index, cx).into_any_element())
            .collect();
        // No language plugin brings a server: they are in the Marketplace.
        let rows = if rows.is_empty() {
            vec![
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .p_3()
                    .rounded(px(ui::RADIUS_MD))
                    .border_1()
                    .border_color(ui.island_border)
                    .child(icon(IconName::Puzzle, ui.dim).size(px(16.)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(tr("No language servers yet"))
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(tr(
                                        "Language plugins bring them: install one for your language in Settings → Plugins.",
                                    )),
                            ),
                    )
                    .child(
                        ui::text_button("open-plugins", tr("Open Plugins"), false, ui).on_click(
                            cx.listener(|this, _, window, cx| {
                                this.select(Section::Plugins, window, cx)
                            }),
                        ),
                    )
                    .into_any_element(),
            ]
        } else {
            rows
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(section_header(
                tr("Language Servers"),
                tr(
                    "Flux starts the server for the language of an open file: errors, completion, go to definition. Servers installed on this Mac are used as they are; those Flux installed can be updated or deleted here.",
                ),
                ui,
            ))
            .child(
                div()
                    .id("auto-install")
                    .flex()
                    .items_center()
                    .gap_3()
                    .p_3()
                    .rounded(px(ui::RADIUS_MD))
                    .border_1()
                    .border_color(ui.island_border)
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| this.set_auto_install(!auto, cx)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(tr("Install missing servers automatically"))
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(tr(
                                        "When a file needs a server that isn't on this Mac, Flux downloads it to:",
                                    ))
                                    .child(
                                        div()
                                            .font_family(theme::code_font())
                                            .text_size(px(theme::TEXT_XS))
                                            .child(servers_dir),
                                    ),
                            ),
                    )
                    .child(ui::switch("auto-install-switch", auto, ui)),
            )
            // Part 10.5: what each server is given lives in `settings.json`.
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .p_3()
                    .rounded(px(ui::RADIUS_MD))
                    .border_1()
                    .border_color(ui.island_border)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(tr("Server settings"))
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(tr(
                                        "Each server's settings, command and environment are in settings.json, under “lsp”: Configure… opens a server's key.",
                                    )),
                            ),
                    )
                    .child(
                        ui::text_button("open-settings-file", tr("Open settings.json"), false, ui)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_settings_file(window, cx)
                            })),
                    ),
            )
            .child(ui::divider(ui))
            .child(div().flex().flex_col().gap_0p5().children(rows))
    }

    /// Version Control: Update Project's method, as JetBrains IDEs' Settings → Git → Update.
    fn render_version_control(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let current = settings::update_method(cx);
        let options = [
            (
                UpdatePreference::Merge,
                tr("Merge"),
                tr("Incoming commits are merged into the current branch"),
            ),
            (
                UpdatePreference::Rebase,
                tr("Rebase"),
                tr("Your local commits are replayed on top of the incoming ones"),
            ),
            (
                UpdatePreference::Ask,
                tr("Ask every time"),
                tr("Update Project asks before it starts"),
            ),
        ];
        let rows = options
            .into_iter()
            .enumerate()
            .map(|(index, (method, title, detail))| {
                let selected = current == method;
                div()
                    .id(("update-method", index))
                    .flex()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .rounded(px(ui::RADIUS_MD))
                    .cursor_pointer()
                    .hover(move |style| style.bg(ui.hover))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        settings::set_update_method(method, cx);
                        cx.notify();
                    }))
                    .child(div().pt(px(2.)).child(ui::radio(
                        ("update-method-radio", index),
                        selected,
                        ui,
                    )))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(title)
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(detail),
                            ),
                    )
            });
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(section_header(
                tr("Version Control"),
                trf(
                    "Git: how Update Project ({0}) brings the commits of the upstream into the current branch. Local changes are stashed for the update and come back after it.",
                    &[&crate::base::keymap::shortcut("git::UpdateProject", "cmd-t")],
                ),
                ui,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_1()
                    .rounded(px(ui::RADIUS_MD))
                    .border_1()
                    .border_color(ui.island_border)
                    .child(
                        div()
                            .px_3()
                            .pt_2()
                            .pb_1()
                            .child(ui::section_label(tr("Update Project"), ui)),
                    )
                    .children(rows),
            )
    }

    /// System Settings: reopening the projects on startup, and where another project opens.
    fn render_system(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let projects = settings::projects(cx);
        let reopen = projects.reopen;
        let options = [
            (
                OpenProjectIn::NewWindow,
                tr("New window"),
                tr("The project gets a window of its own; the open one stays as it is"),
            ),
            (
                OpenProjectIn::ThisWindow,
                tr("This window"),
                tr(
                    "The open project closes, keeping its tabs for next time, and the new one takes its place",
                ),
            ),
            (
                OpenProjectIn::Ask,
                tr("Ask"),
                tr("Flux asks every time; “Don’t ask again” remembers the answer here"),
            ),
        ];
        let rows = options
            .into_iter()
            .enumerate()
            .map(|(index, (choice, title, detail))| {
                let selected = projects.open_in == choice;
                div()
                    .id(("open-project-in", index))
                    .flex()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .rounded(px(ui::RADIUS_MD))
                    .cursor_pointer()
                    .hover(move |style| style.bg(ui.hover))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        settings::update_projects(cx, |projects| projects.open_in = choice);
                        cx.notify();
                    }))
                    .child(div().pt(px(2.)).child(ui::radio(
                        ("open-project-in-radio", index),
                        selected,
                        ui,
                    )))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(title)
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(detail),
                            ),
                    )
            });
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(section_header(
                tr("System Settings"),
                tr("How Flux opens projects: when it starts, and when the window already has one."),
                ui,
            ))
            .child(
                div()
                    .id("reopen-projects")
                    .flex()
                    .items_center()
                    .gap_3()
                    .p_3()
                    .rounded(px(ui::RADIUS_MD))
                    .border_1()
                    .border_color(ui.island_border)
                    .cursor_pointer()
                    .on_click(cx.listener(move |_, _, _, cx| {
                        settings::update_projects(cx, |projects| projects.reopen = !reopen);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(tr("Reopen projects on startup"))
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(tr(
                                        "Flux started from the Dock or the Finder opens the projects that were open when it quit.",
                                    )),
                            ),
                    )
                    .child(ui::switch("reopen-projects-switch", reopen, ui)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_1()
                    .rounded(px(ui::RADIUS_MD))
                    .border_1()
                    .border_color(ui.island_border)
                    .child(
                        div()
                            .px_3()
                            .pt_2()
                            .pb_1()
                            .child(ui::section_label(tr("Open project in"), ui)),
                    )
                    .children(rows),
            )
    }

    /// Notifications: Do Not Disturb, then a row per group with its display.
    fn render_notifications(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let quiet = settings::do_not_disturb(cx);
        let rows: Vec<_> = notification_center::groups(cx)
            .into_iter()
            .enumerate()
            .map(|(index, info)| {
                let key = info.group.key();
                let current = notification_center::display_of(&info.group, cx);
                let segments = self
                    .display_choices
                    .borrow_mut()
                    .entry(key.to_string())
                    .or_default()
                    .clone();
                let pill = segments.pill(
                    Display::ALL.iter().position(|display| *display == current),
                    "display-pill",
                    ui,
                );
                let own_backdrop = pill.is_none();
                let choices = Display::ALL
                    .into_iter()
                    .enumerate()
                    .map(|(place, display)| {
                        let key = key.clone();
                        let selected = display == current;
                        div()
                            .id(SharedString::from(format!(
                                "display-{index}-{}",
                                display.key()
                            )))
                            .px_2()
                            .h(px(24.))
                            .flex()
                            .items_center()
                            .rounded(px(ui::RADIUS_SM))
                            .text_size(px(theme::TEXT_SM))
                            .cursor_pointer()
                            .when(selected, |choice| choice.text_color(ui.foreground))
                            .when(selected && own_backdrop, |choice| {
                                choice.bg(ui.list_selected)
                            })
                            .when(!selected, |choice| {
                                choice.text_color(ui.text_muted).hover(move |style| {
                                    style.bg(ui.hover).text_color(ui.foreground)
                                })
                            })
                            .on_click(cx.listener(move |_, _, _, cx| {
                                settings::set_notification_display(&key, display, cx);
                                cx.notify();
                            }))
                            .child(segments.measure(place))
                            .child(display.label())
                    });
                div()
                    // The id lets the hover fade.
                    .id(("notification-group", index))
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .py_1p5()
                    .rounded(px(ui::RADIUS_MD))
                    .hover(move |style| style.bg(ui.hover))
                    .child(div().flex_1().min_w_0().truncate().child(info.title))
                    // A segmented choice: one of four, the chosen one highlighted.
                    .child(
                        div()
                            .flex_none()
                            .relative()
                            .flex()
                            .gap_0p5()
                            .p_0p5()
                            .rounded(px(ui::RADIUS_MD))
                            .bg(ui.input_background)
                            .border_1()
                            .border_color(ui.input_border)
                            .child(segments.measure_origin())
                            .children(pill)
                            .children(choices),
                    )
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(section_header(
                tr("Notifications"),
                tr(
                    "Results of operations, errors and background tasks go to the Notifications window; a card in the corner shows them as they happen. Choose how each group shows.",
                ),
                ui,
            ))
            .child(
                div()
                    .id("do-not-disturb")
                    .flex()
                    .items_center()
                    .gap_3()
                    .p_3()
                    .rounded(px(ui::RADIUS_MD))
                    .border_1()
                    .border_color(ui.island_border)
                    .cursor_pointer()
                    .on_click(cx.listener(move |_, _, _, cx| {
                        settings::set_do_not_disturb(!quiet, cx);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(tr("Do not disturb"))
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(tr(
                                        "No cards in the corner; notifications still go to the Notifications window.",
                                    )),
                            ),
                    )
                    .child(ui::switch("do-not-disturb-switch", quiet, ui)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .p_1()
                    .rounded(px(ui::RADIUS_MD))
                    .border_1()
                    .border_color(ui.island_border)
                    .when(quiet, |groups| groups.opacity(0.6))
                    .child(
                        div()
                            .px_3()
                            .pt_2()
                            .pb_1()
                            .child(ui::section_label(tr("Groups"), ui)),
                    )
                    .children(rows),
            )
    }

    /// Claude Code: on or off, the CLI, the defaults of new sessions, the chat's switches, more
    /// Drills into Settings → Agents → `<Agent>` and syncs the text inputs to that agent's config.
    fn open_agent_detail(&mut self, agent_id: &str, cx: &mut Context<Self>) {
        let cfg = settings::agent_config(agent_id, cx);
        let args = cfg.extra_args.join(" ");
        let countries = cfg.blocked_countries.join(", ");
        let proxy = match &cfg.proxy {
            flux_agent::ProxyConfig::Custom(url) => url.clone(),
            _ => String::new(),
        };
        // The previous agent's address typed just now is saved first, not dropped.
        if self.proxy_commit.take().is_some() {
            self.commit_agent_proxy(cx);
        }
        // Set `selected_agent` to `None` while populating fields so InputEvent subscribers don't
        // overwrite the previous agent's config during sync.
        self.selected_agent = None;
        self.claude_args
            .update(cx, |input, cx| input.set_text(&args, cx));
        self.countries
            .update(cx, |input, cx| input.set_text(&countries, cx));
        self.agent_proxy
            .update(cx, |input, cx| input.set_text(&proxy, cx));
        self.selected_agent = Some(agent_id.to_string());
        cx.notify();
    }

    /// Saves the typed proxy address of the selected agent once it is an address
    /// ([`settings::proxy_url_valid`]); until then the agent keeps the proxy it had.
    fn commit_agent_proxy(&mut self, cx: &mut Context<Self>) {
        self.proxy_commit = None;
        let Some(agent_id) = self.selected_agent.clone() else {
            return;
        };
        let url = self.agent_proxy.read(cx).text().trim().to_string();
        if !settings::proxy_url_valid(&url) {
            return;
        }
        let proxy = flux_agent::ProxyConfig::Custom(url);
        if settings::agent_config(&agent_id, cx).proxy != proxy {
            settings::update_agent_config(&agent_id, cx, |cfg| cfg.proxy = proxy);
        }
    }

    /// Settings → Agents: overview of connected agents + shared settings (`03`), or drill-down
    /// page for a single agent with breadcrumbs (`03b`).
    fn render_claude(&self, cx: &mut Context<Self>) -> Div {
        if let Some(agent_id) = self.selected_agent.clone() {
            return self.render_agent_detail(&agent_id, cx);
        }
        let ui = Theme::ui(cx);
        let agents_cfg = settings::agents(cx);
        let factories = crate::base::agent_registry::all_factories(cx);
        let enabled_factories = crate::base::agent_registry::enabled_factories(cx);
        let default_factory = crate::base::agent_registry::default_factory(cx);
        let default_id = default_factory.descriptor().id.as_str().to_string();
        let default_name = default_factory.descriptor().name.clone();
        let store = self.claude.read(cx);

        let card = |label: SharedString| {
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .p_1()
                .rounded(px(ui::RADIUS_MD))
                .border_1()
                .border_color(ui.island_border)
                .child(
                    div()
                        .px_3()
                        .pt_2()
                        .pb_1()
                        .child(ui::section_label(label, ui)),
                )
        };

        let shared_switch = |id: &'static str,
                             title: &'static str,
                             detail: &'static str,
                             on: bool,
                             change: fn(&mut settings::AgentsSettings, bool),
                             cx: &mut Context<Self>| {
            div()
                .id(id)
                .flex()
                .items_center()
                .gap_3()
                .px_3()
                .py_2()
                .rounded(px(ui::RADIUS_MD))
                .cursor_pointer()
                .hover(move |style| style.bg(ui.hover))
                .on_click(cx.listener(move |this, _, _, cx| {
                    settings::update_agents(cx, |a| change(a, !on));
                    this.claude.update(cx, |_, cx| cx.notify());
                    cx.notify();
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(title)
                        .child(
                            div()
                                .text_size(px(theme::TEXT_SM))
                                .text_color(ui.dim)
                                .child(detail),
                        ),
                )
                .child(ui::switch(
                    SharedString::from(format!("{id}-switch")),
                    on,
                    ui,
                ))
        };

        // Default agent picker row (segmented pills of enabled agents).
        let default_picker = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .p_0p5()
            .rounded(px(ui::RADIUS_MD))
            .bg(ui.input_background)
            .border_1()
            .border_color(ui.input_border)
            .children(enabled_factories.iter().map(|f| {
                let desc = f.descriptor();
                let id = desc.id.as_str().to_string();
                let chosen = id == default_id;
                let id_click = id.clone();
                div()
                    .id(SharedString::from(format!("default-agent-{id}")))
                    .h(px(26.))
                    .px(px(9.))
                    .rounded(px(ui::RADIUS_SM))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .text_size(px(theme::TEXT_SM))
                    .when(chosen, |p| {
                        p.bg(ui.list_selected)
                            .text_color(ui.foreground)
                            .font_weight(FontWeight::MEDIUM)
                    })
                    .when(!chosen, |p| {
                        p.text_color(ui.text_muted).hover(move |s| s.bg(ui.hover))
                    })
                    .child(crate::base::icons::agent_brand_icon(desc, 12., ui))
                    .child(desc.name.clone())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let id = id_click.clone();
                        settings::update_agents(cx, |a| a.default = Some(id));
                        this.claude
                            .update(cx, |store, cx| store.refresh_default_factory(cx));
                        cx.notify();
                    }))
            }));

        let default_row = div()
            .px_3()
            .py_2()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex_1()
                    .min_w(px(180.))
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(tr("Default agent"))
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.dim)
                            .child(if enabled_factories.is_empty() {
                                tr("No agent enabled — buttons show “Connect an agent…”")
                                    .to_string()
                            } else {
                                trf(
                                    "On buttons: “Explain with {0}”, “Reply with {0}”",
                                    &[&default_name],
                                )
                            }),
                    ),
            )
            .when(!enabled_factories.is_empty(), |row| {
                row.child(default_picker)
            });

        let mut connected_card = card(tr("Connected Agents").into()).child(default_row);

        for factory in &factories {
            let desc = factory.descriptor().clone();
            let id = desc.id.as_str().to_string();
            let cfg = crate::base::agent_registry::agent_settings(&id, cx);
            let runtime = store.agent_state(&id);
            let is_default = id == default_id && cfg.enabled;
            let verdict = region_guard::verdict_for(&id, cx);

            // Build concise metadata line: version · tier · account · model · 5h limit.
            let mut meta: Vec<String> = Vec::new();
            match runtime.map(|r| &r.cli) {
                Some(CliState::Ready {
                    version, account, ..
                }) => {
                    meta.push(version.clone());
                    if let Some(tier) = runtime.and_then(|r| r.tier.as_ref()) {
                        meta.push(tier.clone());
                    }
                    if let Some(acct) = account {
                        meta.push(acct.clone());
                    }
                }
                Some(CliState::SignedOut { version, .. }) => {
                    if let Some(v) = version {
                        meta.push(v.clone());
                    }
                    meta.push(tr("Sign in required").to_string());
                }
                Some(CliState::Missing) => meta.push(tr("Not installed").to_string()),
                Some(CliState::Failed(_)) => meta.push(tr("Doesn't respond").to_string()),
                Some(CliState::NoGitBash) => meta.push(tr("Needs Git for Windows").to_string()),
                Some(CliState::Checking) | None => meta.push(tr("Checking…").to_string()),
            }
            if let Some(model_id) = &cfg.model {
                let model_name = runtime
                    .and_then(|r| {
                        r.models
                            .iter()
                            .find(|m| {
                                m.id == *model_id
                                    || m.resolved.as_deref() == Some(model_id.as_str())
                            })
                            .map(|m| m.display_name.clone())
                    })
                    .unwrap_or_else(|| crate::agents::composer::model_label(model_id));
                // Without an effort here, sessions think at the default one: shown as well.
                let effort_id = cfg.effort.as_deref().unwrap_or(agents::DEFAULT_EFFORT);
                let efforts_list = runtime.map(|r| r.efforts.as_slice()).unwrap_or(&[]);
                let effort_name = crate::agents::composer::effort_short(effort_id, efforts_list);
                meta.push(format!("{model_name} ({effort_name})"));
            }
            if let Some(w) = agents::limits_for(&id, cx).and_then(|l| l.five_hour) {
                meta.push(format!("{} {}%", tr("5h"), agents::percent(w.utilization)));
            }

            let id_for_open = id.clone();
            let id_for_toggle = id.clone();
            let enabled_now = cfg.enabled;

            connected_card = connected_card.child(ui::divider(ui).mx_3()).child(
                div()
                    .id(SharedString::from(format!("settings-agent-row-{id}")))
                    .px_3()
                    .py(px(10.))
                    .rounded(px(ui::RADIUS_MD))
                    .cursor_pointer()
                    .hover(move |s| s.bg(ui.hover))
                    .flex()
                    .items_center()
                    .gap_3()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_agent_detail(&id_for_open, cx);
                    }))
                    .child(icons::agent_avatar_tile(&desc, 34., 16., 8., ui))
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
                                    .flex_wrap()
                                    .items_center()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(ui.foreground)
                                            .child(desc.full_name.clone()),
                                    )
                                    .when(is_default, |r| {
                                        r.child(
                                            div()
                                                .px(px(6.))
                                                .py(px(1.))
                                                .rounded(px(ui::RADIUS_SM))
                                                .bg(ui.accent_soft)
                                                .text_size(px(theme::TEXT_XS))
                                                .text_color(ui.accent_text)
                                                .child(tr("Default agent")),
                                        )
                                    })
                                    .children(region_status::flag_chip(&verdict, ui)),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(meta.join(" · ")),
                            ),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("settings-agent-toggle-{id}")))
                            .flex_none()
                            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation()
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                let id = id_for_toggle.clone();
                                settings::update_agent_config(&id, cx, |c| {
                                    c.enabled = !enabled_now
                                });
                                this.claude.update(cx, |store, cx| {
                                    store.refresh_default_factory(cx);
                                });
                                cx.notify();
                            }))
                            .child(ui::switch(
                                SharedString::from(format!("agent-enabled-{id}")),
                                enabled_now,
                                ui,
                            )),
                    )
                    .child(icon(IconName::ChevronRight, ui.dim).size(px(14.))),
            );
        }

        let shared_card = card(tr("Shared for All Agents").into())
            .child(shared_switch(
                "agents-diff-tabs",
                tr("Open edits in a diff tab"),
                tr("Show proposed changes side-by-side with the source before accepting"),
                agents_cfg.diff_tabs,
                |a, on| a.diff_tabs = on,
                cx,
            ))
            .child(shared_switch(
                "agents-flux-tools",
                tr("Flux and plugin tools (MCP)"),
                tr("Give agents LSP diagnostics, navigation, open files, and plugin tools"),
                agents_cfg.flux_tools,
                |a, on| a.flux_tools = on,
                cx,
            ))
            .child(shared_switch(
                "agents-share-selection",
                tr("Attach editor selection"),
                tr("Automatically add the selected code as a chip on new messages"),
                agents_cfg.share_selection,
                |a, on| a.share_selection = on,
                cx,
            ))
            .child(shared_switch(
                "agents-restore-sessions",
                tr("Restore open project sessions"),
                tr("Restore chat tabs without starting processes until your first message"),
                agents_cfg.restore_sessions,
                |a, on| a.restore_sessions = on,
                cx,
            ))
            .child(shared_switch(
                "agents-shell-commands",
                tr("Shell commands via !"),
                tr("Run commands in the project root and pass output to the agent"),
                agents_cfg.shell_commands,
                |a, on| a.shell_commands = on,
                cx,
            ))
            .child(shared_switch(
                "agents-system-notifications",
                tr("System notifications"),
                tr("Notify when an agent finishes a turn or waits for an answer in the background"),
                agents_cfg.system_notifications,
                |a, on| a.system_notifications = on,
                cx,
            ));

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(section_header(
                tr("Agents"),
                tr("Connected agents and shared rules. The default agent's name appears on editor and plugin buttons."),
                ui,
            ))
            .child(connected_card)
            .child(shared_card)
    }

    /// Drill-down page for one agent: breadcrumbs `‹ Agents › <Agent>`, CLI header, executable,
    /// probed models/effort/modes, country check + proxy, declarative schema fields, and
    /// capabilities checklist (`03b-settings-gemini.png`).
    fn render_agent_detail(&self, agent_id: &str, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let Some(factory) = crate::base::agent_registry::factory(agent_id, cx) else {
            return div().child(tr("Agent not found"));
        };
        let desc = factory.descriptor().clone();
        let caps = *factory.capabilities();
        let cfg = crate::base::agent_registry::agent_settings(agent_id, cx);
        let store = self.claude.read(cx);
        let runtime = store.agent_state(agent_id).cloned().unwrap_or_default();
        let default_id = crate::base::agent_registry::default_factory(cx)
            .descriptor()
            .id
            .as_str()
            .to_string();
        let is_default = default_id == agent_id && cfg.enabled;
        let verdict = region_guard::verdict_for(agent_id, cx);

        let card = |label: SharedString| {
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .p_1()
                .rounded(px(ui::RADIUS_MD))
                .border_1()
                .border_color(ui.island_border)
                .child(
                    div()
                        .px_3()
                        .pt_2()
                        .pb_1()
                        .child(ui::section_label(label, ui)),
                )
        };

        // Breadcrumb: ‹ Agents › Google Gemini
        let breadcrumb = div()
            .flex()
            .items_center()
            .gap_1p5()
            .text_size(px(theme::TEXT_SM))
            .child(
                div()
                    .id("settings-agents-back")
                    .cursor_pointer()
                    .text_color(ui.accent_text)
                    .hover(|s| s.underline())
                    .flex()
                    .items_center()
                    .gap_0p5()
                    .child(icon(IconName::ArrowLeft, ui.accent_text).size(px(12.)))
                    .child(tr("Agents"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.selected_agent = None;
                        cx.notify();
                    })),
            )
            .child(icon(IconName::ChevronRight, ui.dim).size(px(12.)))
            .child(
                div()
                    .text_color(ui.foreground)
                    .font_weight(FontWeight::MEDIUM)
                    .child(desc.full_name.clone()),
            );

        // Header card: tile, CLI label, version badge, default badge, account/limits, action buttons, executable path.
        let version_badge = match &runtime.cli {
            CliState::Ready { version, .. } => Some(version.clone()),
            CliState::SignedOut { version, .. } => version.clone(),
            _ => None,
        };
        let mut status_parts: Vec<String> = Vec::new();
        match &runtime.cli {
            CliState::Ready { account, .. } => {
                if let Some(acct) = account {
                    status_parts.push(trf("Account: {0}", &[acct]));
                } else {
                    status_parts.push(tr("Signed in").to_string());
                }
                if let Some(tier) = &runtime.tier {
                    status_parts.push(tier.clone());
                }
                if let Some(lim) = agents::limits_for(agent_id, cx) {
                    if let Some(w) = lim.five_hour {
                        status_parts.push(format!(
                            "{} {}%",
                            tr("5h"),
                            agents::percent(w.utilization)
                        ));
                    }
                    if let Some(w) = lim.seven_day {
                        status_parts.push(format!(
                            "{} {}%",
                            tr("7d"),
                            agents::percent(w.utilization)
                        ));
                    }
                }
            }
            CliState::SignedOut { .. } => status_parts.push(tr("Sign in required").to_string()),
            CliState::Missing => status_parts.push(tr("Not installed").to_string()),
            // The agent's own words go after Flux's: they are English and technical.
            CliState::Failed(err) => {
                status_parts.push(tr("Doesn't respond").to_string());
                status_parts.push(err.clone());
            }
            CliState::NoGitBash => status_parts.push(tr("Needs Git for Windows").to_string()),
            CliState::Checking => status_parts.push(tr("Checking…").to_string()),
        }

        let id_check = agent_id.to_string();
        let id_default = agent_id.to_string();
        let login_cmd = factory.login_command(&cfg);
        let is_signed_out = matches!(runtime.cli, CliState::SignedOut { .. });
        let id_path_choose = agent_id.to_string();
        let id_path_reset = agent_id.to_string();
        let path_label = |path: &std::path::Path| crate::agents::shorten(&tilde(path), 44);
        let (path_text, path_color) = match (&cfg.executable, runtime.cli.executable()) {
            (Some(path), _) => (path_label(path), ui.foreground),
            (None, Some(executable)) => (path_label(executable), ui.foreground),
            (None, None) if runtime.cli == CliState::Checking => {
                (tr("Looking…").to_string(), ui.dim)
            }
            (None, None) => (tr("Not found").to_string(), ui.warning),
        };
        let has_custom_path = cfg.executable.is_some();

        let header_card = div()
            .rounded(px(ui::RADIUS_MD))
            .border_1()
            .border_color(ui.island_border)
            .p_3()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .min_w(px(200.))
                            .flex_1()
                            .child(icons::agent_avatar_tile(&desc, 40., 18., 10., ui))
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
                                            .flex_wrap()
                                            .items_center()
                                            .gap_1p5()
                                            .child(
                                                div()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(ui.foreground)
                                                    .child(desc.full_name.clone()),
                                            )
                                            .children(version_badge.map(|v| {
                                                div()
                                                    .px(px(6.))
                                                    .py(px(1.))
                                                    .rounded(px(ui::RADIUS_SM))
                                                    .bg(UiColors::tint(ui.success, 0.16))
                                                    .text_size(px(theme::TEXT_XS))
                                                    .text_color(ui.success)
                                                    .child(v)
                                            }))
                                            .when(is_default, |r| {
                                                r.child(
                                                    div()
                                                        .px(px(6.))
                                                        .py(px(1.))
                                                        .rounded(px(ui::RADIUS_SM))
                                                        .bg(ui.accent_soft)
                                                        .text_size(px(theme::TEXT_XS))
                                                        .text_color(ui.accent_text)
                                                        .child(tr("Default agent")),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(theme::TEXT_SM))
                                            .text_color(ui.dim)
                                            .child(status_parts.join(" · ")),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1p5()
                            .child(
                                ui::text_button("agent-detail-check", tr("Check"), false, ui)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.claude
                                            .update(cx, |s, cx| s.check_agent(&id_check, cx));
                                    })),
                            )
                            .when(!is_default && cfg.enabled, |bar| {
                                bar.child(
                                    ui::text_button(
                                        "agent-detail-make-default",
                                        tr("Make Default"),
                                        false,
                                        ui,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            let id = id_default.clone();
                                            settings::update_agents(cx, |a| a.default = Some(id));
                                            this.claude
                                                .update(cx, |s, cx| s.refresh_default_factory(cx));
                                            cx.notify();
                                        },
                                    )),
                                )
                            })
                            .children(login_cmd.map(|cmd| {
                                let label = if is_signed_out {
                                    tr("Sign In")
                                } else {
                                    tr("In Terminal")
                                };
                                let formatted = agents::format_terminal_command(&cmd);
                                let id_watch = agent_id.to_string();
                                let btn = if is_signed_out {
                                    ui::primary_button("agent-detail-login", label, true, ui)
                                } else {
                                    ui::text_button("agent-detail-login", label, false, ui)
                                };
                                btn.on_click(cx.listener(move |this, _, window, cx| {
                                    this.claude.update(cx, |s, cx| {
                                        s.watch_sign_in_for(&id_watch, cx);
                                    });
                                    window.dispatch_action(
                                        Box::new(agents::TypeInTerminal(formatted.clone())),
                                        cx,
                                    );
                                }))
                            })),
                    ),
            )
            .child(ui::divider(ui))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(tr("Executable"))
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(tr("Empty — search PATH")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .px_2()
                                    .py_1()
                                    .rounded(px(ui::RADIUS_SM))
                                    .bg(ui.input_background)
                                    .border_1()
                                    .border_color(ui.input_border)
                                    .font_family(theme::code_font())
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(path_color)
                                    .child(path_text),
                            )
                            .child(
                                ui::text_button("agent-path-choose", tr("Choose…"), false, ui)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.choose_agent_executable(
                                            id_path_choose.clone(),
                                            window,
                                            cx,
                                        )
                                    })),
                            )
                            .when(has_custom_path, |r| {
                                r.child(
                                    ui::text_button("agent-path-reset", tr("Reset"), false, ui)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            settings::update_agent_config(
                                                &id_path_reset,
                                                cx,
                                                |c| c.path = None,
                                            );
                                            this.claude.update(cx, |s, cx| {
                                                s.check_agent(&id_path_reset, cx)
                                            });
                                        })),
                                )
                            }),
                    ),
            );

        // New Sessions card: dynamic models, efforts, and modes from the agent factory/probe.
        let model_options: Vec<(Option<String>, String)> =
            std::iter::once((None, tr("Default").to_string()))
                .chain(
                    runtime
                        .models
                        .iter()
                        .map(|m| (Some(m.id.clone()), m.display_name.clone())),
                )
                .collect();
        let efforts_src = if runtime.efforts.is_empty() {
            factory.default_efforts()
        } else {
            runtime.efforts.clone()
        };
        // "Default" is an effort of its own, not the model's: it names it.
        let default_effort = trf(
            "Default: {0}",
            &[&crate::agents::composer::effort_short(
                agents::DEFAULT_EFFORT,
                &efforts_src,
            )],
        );
        let effort_options: Vec<(Option<String>, String)> = std::iter::once((None, default_effort))
            .chain(efforts_src.iter().map(|e| {
                (
                    Some(e.id.clone()),
                    crate::agents::composer::effort_short(&e.id, &efforts_src),
                )
            }))
            .collect();
        let modes_src = if runtime.modes.is_empty() {
            factory.default_modes()
        } else {
            runtime.modes.clone()
        };
        let mode_options: Vec<(Option<String>, String)> =
            std::iter::once((None, tr("Default").to_string()))
                .chain(modes_src.iter().map(|m| {
                    (
                        Some(m.id.clone()),
                        crate::agents::composer::mode_role_label(m.role, &m.name),
                    )
                }))
                .collect();

        let render_pills = |row_id: String,
                            label: &'static str,
                            options: Vec<(Option<String>, String)>,
                            selected: Option<String>,
                            aid: String,
                            setter: fn(&mut settings::AgentConfig, Option<String>),
                            cx: &mut Context<Self>| {
            div()
                .flex()
                .flex_col()
                .gap_1p5()
                .px_3()
                .py_1p5()
                .child(div().text_color(ui.text_muted).child(label))
                .child(div().flex().flex_wrap().gap_1().children(
                    options.into_iter().enumerate().map(|(i, (val, title))| {
                        let chosen = selected == val;
                        let aid = aid.clone();
                        div()
                            .id(SharedString::from(format!("{row_id}-{i}")))
                            .h(px(26.))
                            .px(px(9.))
                            .rounded(px(ui::RADIUS_SM))
                            .border_1()
                            .border_color(if chosen {
                                UiColors::tint(ui.accent, 0.45)
                            } else {
                                ui.input_border
                            })
                            .bg(if chosen {
                                ui.accent_soft
                            } else {
                                ui.input_background
                            })
                            .cursor_pointer()
                            .hover(move |s| s.bg(ui.hover))
                            .flex()
                            .items_center()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(if chosen { ui.foreground } else { ui.text_muted })
                            .child(title)
                            .on_click(cx.listener(move |_, _, _, cx| {
                                let val = val.clone();
                                settings::update_agent_config(&aid, cx, |c| setter(c, val));
                                cx.notify();
                            }))
                    }),
                ))
        };

        let mut defaults_card =
            card(tr("New Sessions · Lists from Agent").into()).child(render_pills(
                format!("agent-{agent_id}-model"),
                tr("Model"),
                model_options,
                cfg.model.clone(),
                agent_id.to_string(),
                |c, v| c.model = v,
                cx,
            ));
        if effort_options.len() > 1 {
            defaults_card = defaults_card.child(render_pills(
                format!("agent-{agent_id}-effort"),
                tr("Effort"),
                effort_options,
                cfg.effort.clone(),
                agent_id.to_string(),
                |c, v| c.effort = v,
                cx,
            ));
        }
        if mode_options.len() > 1 {
            defaults_card = defaults_card.child(render_pills(
                format!("agent-{agent_id}-mode"),
                tr("Permissions"),
                mode_options,
                cfg.mode.clone(),
                agent_id.to_string(),
                |c, v| c.mode = v,
                cx,
            ));
        }

        // Country Check + Proxy card.
        let id_country_toggle = agent_id.to_string();
        let country_on = cfg.country_check;
        let proxy_choice = match &cfg.proxy {
            flux_agent::ProxyConfig::Custom(_) => 2,
            // The custom pill was chosen and no address is saved yet: its field shows.
            _ if self.custom_proxy_for.as_deref() == Some(agent_id) => 2,
            flux_agent::ProxyConfig::System => 0,
            flux_agent::ProxyConfig::Direct => 1,
        };
        let is_custom_proxy = proxy_choice == 2;
        let proxy_text = self.agent_proxy.read(cx).text().trim().to_string();
        let proxy_typo = (is_custom_proxy
            && !proxy_text.is_empty()
            && !settings::proxy_url_valid(&proxy_text))
        .then(|| {
            div()
                .flex()
                .gap_1p5()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.warning)
                .child(
                    div()
                        .flex_none()
                        .h(px(16.))
                        .flex()
                        .items_center()
                        .child(icon(IconName::Warning, ui.warning).size(px(13.))),
                )
                .child(div().flex_1().min_w_0().child(tr(
                    "Not a proxy address: http://host:port or socks5://host:port. The agent keeps its proxy until it's fixed.",
                )))
        });
        let proxy_pills = div().flex().flex_wrap().gap_1().children(
            [
                (0usize, tr("System proxy")),
                (1, tr("Direct")),
                (2, tr("Custom proxy")),
            ]
            .into_iter()
            .map(|(idx, label)| {
                let chosen = proxy_choice == idx;
                let aid = agent_id.to_string();
                div()
                    .id(SharedString::from(format!("agent-proxy-{agent_id}-{idx}")))
                    .h(px(26.))
                    .px(px(10.))
                    .rounded(px(ui::RADIUS_SM))
                    .border_1()
                    .border_color(if chosen {
                        UiColors::tint(ui.accent, 0.45)
                    } else {
                        ui.input_border
                    })
                    .bg(if chosen {
                        ui.accent_soft
                    } else {
                        ui.input_background
                    })
                    .cursor_pointer()
                    .hover(move |s| s.bg(ui.hover))
                    .flex()
                    .items_center()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(if chosen { ui.foreground } else { ui.text_muted })
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let new_proxy = match idx {
                            0 => Some(flux_agent::ProxyConfig::System),
                            1 => Some(flux_agent::ProxyConfig::Direct),
                            // The field shows; an address is saved once there is one.
                            _ => {
                                let text = this.agent_proxy.read(cx).text().trim().to_string();
                                settings::proxy_url_valid(&text)
                                    .then_some(flux_agent::ProxyConfig::Custom(text))
                            }
                        };
                        this.custom_proxy_for = (idx == 2).then(|| aid.clone());
                        this.proxy_commit = None;
                        if let Some(new_proxy) = new_proxy {
                            settings::update_agent_config(&aid, cx, |c| c.proxy = new_proxy);
                        }
                        cx.notify();
                    }))
            }),
        );

        let country_card = card(tr("Country Check").into())
            .child(
                div()
                    .id(SharedString::from(format!("agent-country-check-{agent_id}")))
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .rounded(px(ui::RADIUS_MD))
                    .cursor_pointer()
                    .hover(move |s| s.bg(ui.hover))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        settings::update_agent_config(&id_country_toggle, cx, |c| {
                            c.country_check = !country_on
                        });
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2()
                                    .child(trf("Block {0} by IP country", &[&desc.name]))
                                    .children(region_status::flag_chip(&verdict, ui)),
                            )
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(trf(
                                        "Stops only {0} sessions and processes.",
                                        &[&desc.name],
                                    )),
                            ),
                    )
                    .child(ui::switch(
                        SharedString::from(format!("agent-country-switch-{agent_id}")),
                        country_on,
                        ui,
                    )),
            )
            .child(self.render_countries_for(agent_id, &desc.name, country_on, cx))
            .child(self.render_region_now_for(agent_id, cx))
            .child(
                div()
                    .px_3()
                    .py_2()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .child(tr("Proxy for check and launch"))
                                    .child(
                                        div()
                                            .text_size(px(theme::TEXT_SM))
                                            .text_color(ui.dim)
                                            .child(tr(
                                                "A custom proxy applies to both the agent process and its country check.",
                                            )),
                                    ),
                            )
                            .child(proxy_pills),
                    )
                    .when(is_custom_proxy, |box_div| {
                        box_div
                            .child(self.agent_proxy.clone())
                            .children(proxy_typo)
                    }),
            );

        // Declarative agent-specific settings from `factory.settings_schema()` + extra args.
        let mut specific_card = card(trf("{0} Settings", &[&desc.name]).into());
        for field in factory.settings_schema().to_vec() {
            let field_label = tr(&field.label).to_string();
            let field_desc = field.description.as_deref().map(|d| tr(d).to_string());
            match &field.kind {
                flux_agent::SettingKind::Bool { default } => {
                    let on = cfg
                        .custom
                        .get(&field.key)
                        .and_then(|v| v.as_bool())
                        .unwrap_or(*default);
                    let aid = agent_id.to_string();
                    let key = field.key.clone();
                    specific_card = specific_card.child(
                        div()
                            .id(SharedString::from(format!(
                                "agent-schema-{agent_id}-{}",
                                field.key
                            )))
                            .flex()
                            .items_center()
                            .gap_3()
                            .px_3()
                            .py_2()
                            .rounded(px(ui::RADIUS_MD))
                            .cursor_pointer()
                            .hover(move |s| s.bg(ui.hover))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                settings::update_agent_config(&aid, cx, |c| {
                                    c.custom.insert(key.clone(), serde_json::json!(!on));
                                });
                                this.claude.update(cx, |_, cx| cx.notify());
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .child(field_label)
                                    .children(field_desc.map(|d| {
                                        div()
                                            .text_size(px(theme::TEXT_SM))
                                            .text_color(ui.dim)
                                            .child(d)
                                    })),
                            )
                            .child(ui::switch(
                                SharedString::from(format!(
                                    "agent-schema-switch-{agent_id}-{}",
                                    field.key
                                )),
                                on,
                                ui,
                            )),
                    );
                }
                flux_agent::SettingKind::Select { default, options } => {
                    let current = cfg
                        .custom
                        .get(&field.key)
                        .and_then(|v| v.as_str())
                        .unwrap_or(default.as_str())
                        .to_string();
                    let aid = agent_id.to_string();
                    let key = field.key.clone();
                    specific_card = specific_card.child(
                        div()
                            .px_3()
                            .py_2()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(field_label)
                            .child(div().flex().flex_wrap().gap_1().children(
                                options.iter().enumerate().map(|(i, opt)| {
                                    let chosen = current == opt.value;
                                    let aid = aid.clone();
                                    let key = key.clone();
                                    let val = opt.value.clone();
                                    let opt_label = tr(&opt.label).to_string();
                                    div()
                                        .id(SharedString::from(format!(
                                            "agent-schema-sel-{agent_id}-{key}-{i}"
                                        )))
                                        .h(px(26.))
                                        .px(px(9.))
                                        .rounded(px(ui::RADIUS_SM))
                                        .border_1()
                                        .border_color(if chosen {
                                            UiColors::tint(ui.accent, 0.45)
                                        } else {
                                            ui.input_border
                                        })
                                        .bg(if chosen {
                                            ui.accent_soft
                                        } else {
                                            ui.input_background
                                        })
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .text_size(px(theme::TEXT_SM))
                                        .text_color(if chosen {
                                            ui.foreground
                                        } else {
                                            ui.text_muted
                                        })
                                        .child(opt_label)
                                        .on_click(cx.listener(move |_, _, _, cx| {
                                            settings::update_agent_config(&aid, cx, |c| {
                                                c.custom
                                                    .insert(key.clone(), serde_json::json!(val));
                                            });
                                            cx.notify();
                                        }))
                                }),
                            )),
                    );
                }
                flux_agent::SettingKind::Text { .. }
                | flux_agent::SettingKind::StringList { .. } => {}
            }
        }
        specific_card = specific_card.child(
            div()
                .px_3()
                .py_2()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .text_color(ui.text_muted)
                        .child(tr("Additional arguments")),
                )
                .child(self.claude_args.clone()),
        );

        // Capabilities summary card: "What <Agent> can do in Flux".
        let cap_rows: Vec<(bool, &'static str)> = vec![
            (caps.file_rollback, tr("Edits with diff, review & rollback")),
            (
                caps.questions || caps.plan_approval,
                tr("Multiple-choice questions & plan"),
            ),
            (caps.mcp_tools, tr("Flux and plugin tools")),
            (caps.history, tr("Session history & resume")),
            (
                caps.images || caps.context_usage,
                tr("Images & context usage"),
            ),
            (caps.rate_limits, tr("Subscription limits (5 h & weekly)")),
            (
                caps.edit_diff_before_accept,
                tr("Edit proposed diff before accepting"),
            ),
            (caps.live_subagents, tr("Live subagent progress")),
        ];
        let caps_card = card(trf("What {0} can do in Flux", &[&desc.name]).into()).child(
            div()
                .px_3()
                .pb_2()
                .pt_1()
                .flex()
                .flex_wrap()
                .gap_x_4()
                .gap_y_1p5()
                .children(cap_rows.into_iter().map(|(ok, label)| {
                    div()
                        .min_w(px(210.))
                        .flex_1()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(if ok { ui.text_muted } else { ui.dim })
                        .child(if ok {
                            icon(IconName::Check, ui.success).size(px(12.))
                        } else {
                            icon(IconName::Minus, ui.dim).size(px(12.))
                        })
                        .child(label)
                })),
        );

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(breadcrumb)
            .child(header_card)
            .child(defaults_card)
            .child(country_card)
            .child(specific_card)
            .child(caps_card)
    }

    /// "Choose…": picks an agent executable from a file panel and re-probes that agent.
    fn choose_agent_executable(
        &mut self,
        agent_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(tr("Choose").into()),
        });
        let store = self.claude.downgrade();
        window
            .spawn(cx, async move |cx| {
                let Ok(Ok(Some(paths))) = paths.await else {
                    return;
                };
                let Some(path) = paths.into_iter().next() else {
                    return;
                };
                cx.update(|_, cx| {
                    settings::update_agent_config(&agent_id, cx, |c| c.path = Some(path));
                    store
                        .update(cx, |store, cx| store.check_agent(&agent_id, cx))
                        .ok();
                })
                .ok();
            })
            .detach();
    }

    /// Country Check: blocked countries input and chips for `agent_id`.
    fn render_countries_for(
        &self,
        agent_id: &str,
        agent_name: &str,
        on: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let text = self.countries.read(cx).text();
        let invalid = flux_agent::region::invalid_codes(&text);
        let codes = settings::agent_config(agent_id, cx).blocked_countries;
        let chips = codes.iter().map(|code| {
            let name = region_guard::country_name(code);
            div()
                .flex_none()
                .h(px(26.))
                .pl(px(8.))
                .pr(px(10.))
                .flex()
                .items_center()
                .gap_1p5()
                .rounded(px(13.))
                .bg(ui.input_background)
                .border_1()
                .border_color(ui.input_border)
                .text_size(px(theme::TEXT_SM))
                .child(region_status::flag(code, 14.))
                .child(
                    div()
                        .text_color(ui.foreground)
                        .child(name.clone().unwrap_or_else(|| code.clone())),
                )
                .when(name.is_some(), |chip| {
                    chip.child(div().text_color(ui.dim).child(code.clone()))
                })
        });
        let note = codes.is_empty().then(|| {
            div()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.warning)
                .child(trf(
                    "No countries on the list: {0} is blocked only when the country can't be found out.",
                    &[&agent_name],
                ))
        });
        let typos = (!invalid.is_empty()).then(|| {
            div()
                .flex()
                .gap_1p5()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.warning)
                .child(
                    div()
                        .flex_none()
                        .h(px(16.))
                        .flex()
                        .items_center()
                        .child(icon(IconName::Warning, ui.warning).size(px(13.))),
                )
                .child(div().flex_1().min_w_0().child(trf(
                    "Not country codes: {0}. The list stays as it was until they are fixed.",
                    &[&invalid.join(", ")],
                )))
        });
        div()
            .px_3()
            .pt_1()
            .pb_2()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_color(ui.text_muted)
                    .child(tr("Blocked countries")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(self.countries.clone())
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.dim)
                            .child(tr(
                                "Two-letter country codes, separated by commas: RU, BY, IR.",
                            )),
                    ),
            )
            .when(!codes.is_empty(), |list| {
                list.child(div().pt_0p5().flex().flex_wrap().gap_1p5().children(chips))
            })
            .children(note)
            .children(typos)
            .with_transition(
                "countries-dim",
                if on { 1. } else { 0.6 },
                motion::FADE,
                |list, opacity| list.opacity(opacity),
            )
    }

    /// Country Check status box for a specific `agent_id`.
    fn render_region_now_for(&self, agent_id: &str, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let verdict = region_guard::verdict_for(agent_id, cx);
        let agent_name = crate::base::agent_registry::descriptor(agent_id, cx)
            .map(|desc| desc.name)
            .unwrap_or_else(|| agent_id.to_string());
        let asking = region_guard::global(cx).is_some_and(|guard| guard.read(cx).is_checking());
        let place = match &verdict {
            Verdict::Off => tr("Not checked").to_string(),
            Verdict::Checking => tr("Checking the country of the IP address…").to_string(),
            Verdict::Unknown(_) => tr("The country of the IP address is unknown").to_string(),
            verdict => region_status::place(verdict).unwrap_or_default(),
        };
        let checked = match (region_status::checked(&verdict), asking) {
            (_, true) if verdict != Verdict::Checking => Some(tr("checking now…").to_string()),
            (Some(_), _) => verdict
                .checked_at()
                .map(|at| trf("checked {0}", &[&region_status::ago(at)])),
            (None, _) => None,
        };
        let mark =
            region_status::mark(&verdict, 20., "settings-region-pulse", ui).unwrap_or_else(|| {
                icon(IconName::Globe, ui.dim)
                    .size(px(18.))
                    .into_any_element()
            });
        div()
            .mx_3()
            .mt_1()
            .mb_1p5()
            .px_3()
            .py(px(10.))
            .flex()
            .items_center()
            .gap_3()
            .rounded(px(ui::RADIUS_MD))
            .bg(ui.input_background)
            .border_1()
            .border_color(if verdict.blocks() {
                UiColors::tint(ui.error, 0.4)
            } else {
                ui.input_border
            })
            .child(
                div()
                    .flex_none()
                    .w(px(24.))
                    .flex()
                    .justify_center()
                    .child(mark),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(div().text_color(ui.foreground).child(place))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_x_1()
                            .text_size(px(theme::TEXT_SM))
                            .child(
                                div()
                                    .text_color(region_status::tone(&verdict, ui))
                                    .child(region_status::state(&verdict, &agent_name)),
                            )
                            .children(checked.map(|checked| {
                                div().text_color(ui.dim).child(format!("· {checked}"))
                            })),
                    ),
            )
            .when(verdict != Verdict::Off, |row| {
                row.child(
                    ui::available(
                        ui::text_button(
                            "claude-country-check-again",
                            if asking {
                                tr("Checking…")
                            } else {
                                tr("Check Again")
                            },
                            false,
                            ui,
                        ),
                        !asking,
                    )
                    .when(!asking, |button| {
                        button.on_click(cx.listener(|_, _, _, cx| {
                            region_guard::check_again(cx);
                            cx.notify();
                        }))
                    }),
                )
            })
    }

    /// About: the logo with the name, version, and description; then the facts in rows — the build,
    /// this Mac — and the buttons of a report.
    fn render_about(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let version = env!("CARGO_PKG_VERSION");
        let machine = feedback::machine();
        let identity = div()
            .flex()
            .items_center()
            .gap_4()
            .child(logo_tile(ABOUT_LOGO_SIZE, ui))
            .child(
                div()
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
                                    .text_size(px(theme::TEXT_XL))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(ui.foreground)
                                    .child("Flux"),
                            )
                            .child(ui::badge(format!("v{version}"), ui.accent_text))
                            // A beta says so (part 10.8).
                            .when(
                                flux_update::Channel::of(&flux_update::current_version())
                                    == flux_update::Channel::Beta,
                                |row| row.child(ui::badge(tr("Beta"), ui.warning)),
                            ),
                    )
                    .child(
                        div()
                            .text_color(ui.text_muted)
                            .child(tr("A fast, minimal code editor")),
                    ),
            );
        let repository = div()
            .id("about-repository")
            .text_color(ui.accent_text)
            .cursor_pointer()
            .hover(|style| style.underline())
            .on_click(|_, _, cx| cx.open_url(&format!("https://{REPOSITORY}")))
            .child(REPOSITORY)
            .into_any_element();
        // The system's name labels its version: "macOS" — "26.1 (25B78)", "Windows" — "11 24H2
        // (26100.4061)".
        let version = machine
            .macos
            .strip_prefix(feedback::SYSTEM_NAME)
            .map(str::trim_start)
            .filter(|version| !version.is_empty())
            .unwrap_or(&machine.macos)
            .to_string();
        let facts = [
            (tr("Version"), plain(machine.version.clone(), ui)),
            (feedback::SYSTEM_NAME, plain(version, ui)),
            (tr("Computer"), plain(feedback::computer(), ui)),
            (tr("License"), plain(env!("CARGO_PKG_LICENSE"), ui)),
            (tr("Developer"), plain(DEVELOPER, ui)),
            (tr("Source code"), repository),
        ];
        // Copy last: «Copied» is wider and moves nothing.
        let buttons = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                ui::text_button("about-report-bug", tr("Report a Bug…"), false, ui)
                    .on_click(|_, _, cx| feedback::report_bug(None, cx)),
            )
            .child(
                ui::copy_button("about-copy", &self.about_copied, ui)
                    .tooltip(ui::tooltip(
                        tr("The version, macOS, the computer and the plugins — for a report"),
                        None,
                    ))
                    .on_click(cx.listener(|this, _, _, cx| this.copy_about(cx))),
            );
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(identity)
            .child(ui::divider(ui))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .children(facts.into_iter().map(|(label, value)| {
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .flex_none()
                                    .w(px(ABOUT_LABEL_WIDTH))
                                    .text_color(ui.dim)
                                    .child(label),
                            )
                            .child(value)
                    })),
            )
            .child(buttons)
    }

    /// About → Copy: the facts for a report, with this window's plugins.
    fn copy_about(&mut self, cx: &mut Context<Self>) {
        let text = feedback::system_info_with(&self.plugins, cx).to_text();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.about_copied.now(cx);
    }
}

/// The logo on a tile like the app icon: dark glass, a highlight, the colored spark, and a soft
/// accent glow.
fn logo_tile(size: f32, ui: UiColors) -> Div {
    let radius = size * 0.25;
    div()
        .relative()
        .flex_none()
        .size(px(size))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(radius))
        .bg(linear_gradient(
            180.,
            linear_color_stop(ui.elevated, 0.),
            linear_color_stop(UiColors::tint(ui.island, 1.), 1.),
        ))
        .border_1()
        .border_color(ui.elevated_border)
        .shadow(vec![
            BoxShadow {
                color: UiColors::tint(ui.accent, 0.30),
                offset: point(px(0.), px(size * 0.13)),
                blur_radius: px(size * 0.42),
                spread_radius: px(-6.),
            },
            BoxShadow {
                color: UiColors::tint(ui.shadow, 0.3),
                offset: point(px(0.), px(2.)),
                blur_radius: px(6.),
                spread_radius: px(0.),
            },
        ])
        .child(ui::sheen(ui, radius))
        .child(img(icons::LOGO).size(px(size * 0.68)))
}

/// The rows of Settings → Language Servers: the servers of the turned-on language plugins, each
/// with its plugin's name.
fn server_rows(plugins: &Entity<PluginStore>, cx: &App) -> Vec<ServerRow> {
    let store = plugins.read(cx);
    crate::base::contributions::servers(cx)
        .into_iter()
        .map(|config| {
            let plugin = crate::base::contributions::server_plugin(&config.name, cx)
                .map(|id| match store.plugin(&id) {
                    Some(plugin) => plugin.name().to_string(),
                    None => id,
                })
                .unwrap_or_default();
            ServerRow {
                effective: lsp::settings::effective(&config, cx),
                config,
                plugin: plugin.into(),
                source: None,
                installable: Ok(()),
            }
        })
        .collect()
}

/// A section's title and its description.
fn section_header(title: &'static str, description: impl Into<SharedString>, ui: UiColors) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_size(px(theme::TEXT_LG))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(div().text_color(ui.text_muted).child(description.into()))
}

/// A value in About: plain text that can be selected by eye, not edited.
fn plain(text: impl Into<SharedString>, ui: UiColors) -> AnyElement {
    div()
        .text_color(ui.foreground)
        .child(text.into())
        .into_any_element()
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        // The row asked for comes into view once the sidebar is laid out (the next frame, when
        // Settings have just opened); the selection's backdrop is the sidebar's first child.
        if let Some(row) = self.reveal {
            if self.sidebar_scroll.bounds().size.height > px(0.) {
                self.reveal = None;
                self.sidebar_scroll.scroll_to_item(1 + row);
            } else {
                window.request_animation_frame();
            }
        }
        // The Plugins page scrolls its list and its details apart: it takes the whole height.
        let content = match self.section.clone() {
            Section::Theme | Section::Interface | Section::FileIcons | Section::Language => {
                Some(match &self.appearance {
                    Some(page) => page.clone().into_any_element(),
                    None => div().into_any_element(),
                })
            }
            Section::System => Some(self.render_system(cx).into_any_element()),
            Section::Editor => Some(match &self.editor {
                Some(page) => page.clone().into_any_element(),
                None => div().into_any_element(),
            }),
            Section::Updates => Some(match &self.updates {
                Some(page) => page.clone().into_any_element(),
                None => div().into_any_element(),
            }),
            Section::LanguageServers => Some(self.render_language_servers(cx).into_any_element()),
            Section::VersionControl => Some(self.render_version_control(cx).into_any_element()),
            Section::Notifications => Some(self.render_notifications(cx).into_any_element()),
            Section::Claude => Some(self.render_claude(cx).into_any_element()),
            Section::Plugins => None,
            Section::Plugin(id) => Some(match self.plugin_pages.get(&id) {
                Some(page) => page.clone().into_any_element(),
                None => div().into_any_element(),
            }),
            Section::About => Some(self.render_about(cx).into_any_element()),
            Section::Memory => Some(match &self.memory {
                Some(page) => page.clone().into_any_element(),
                None => div().into_any_element(),
            }),
        };
        // A page coming in fades in rising a little, once: keyed by the section, so the page shown
        // doesn't play it again when it redraws.
        let appear = motion::Appear::slide(0., PAGE_RISE).curve(motion::POP);
        let page = SharedString::from(format!("settings-page-{}", self.section.key()));
        let content = match content {
            // Each section scrolls on its own: a page comes in at its top, not where the last
            // one was scrolled to.
            Some(content) => div()
                .id(SharedString::from(format!(
                    "settings-content-{}",
                    self.section.key()
                )))
                .flex_1()
                .min_w_0()
                .overflow_y_scroll()
                .p_4()
                .child(appear.apply(page, div().child(content)))
                .into_any_element(),
            None => appear.apply(
                page,
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .children(self.manager.clone()),
            ),
        };
        let viewport = window.viewport_size();
        let width = WIDTH.min(f32::from(viewport.width) - 2. * WINDOW_MARGIN);
        let height = ui::dialog_height(HEIGHT, window);
        ui::popover(ui)
            .key_context("Settings")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .on_action(
                cx.listener(|this, _: &About, window, cx| this.select(Section::About, window, cx)),
            )
            .on_action(cx.listener(|this, _: &ShowMemoryReport, window, cx| {
                this.select(Section::Memory, window, cx)
            }))
            .w(px(width))
            .h(px(height))
            .flex()
            .flex_col()
            .text_size(px(theme::TEXT_MD))
            .child(
                div()
                    .flex_none()
                    .h(px(44.))
                    .px_4()
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(ui.divider)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(icon(IconName::Settings, ui.text_muted).size(px(15.)))
                            .child(tr("Settings")),
                    )
                    .child(
                        ui::icon_button("settings-close", IconName::Close, ui)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(self.render_sidebar(cx))
                    .child(content),
            )
    }
}

/// Where installed servers live, for the description.
fn dirs_label() -> String {
    std::env::var_os("FLUX_SERVERS_DIR")
        .filter(|dir| !dir.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| flux_platform::paths::support_dir().map(|dir| dir.join("servers")))
        .map(|dir| tilde(&dir))
        .unwrap_or_default()
}

/// Shown on the launchpad: whether Settings are open in this window.
pub fn is_open(workspace: &Workspace) -> bool {
    workspace.modal_is::<SettingsView>()
}
