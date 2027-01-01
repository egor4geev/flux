// Windows: a windowed app — no console window comes up with it. Debug builds keep theirs: the log
// echoes there.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use flux_agents as agents;
mod app;
use flux_base as base;
mod debug;
use flux_editor as editor;
use flux_flows as flows;
mod frame;
use flux_base::i18n;
use flux_git_ui as git;
use flux_media_ui as media;
use flux_plugins as plugins;
mod project;
mod run;
mod search;
use flux_terminal as terminal;
mod welcome;
mod workspace;

use std::path::{PathBuf, absolute};

use flux_search::find_vcs_root;

use gpui::{App, Application};

use base::theme::Theme;

fn main() {
    let started = std::time::Instant::now();
    flux_syntax::count_tree_sitter_memory();
    // MCP stdio bridge mode (`flux --mcp-bridge <endpoint>`): invoked by agents such as
    // `agy acp` to talk to Flux's in-window MCP server. Runs headless without logging, single-
    // instance handover, or gpui initialization.
    {
        let mut raw_args = std::env::args().skip(1);
        if raw_args.next().as_deref() == Some(flux_agent::mcp_bridge::MCP_BRIDGE_FLAG)
            && let Some(endpoint) = raw_args.next()
        {
            if let Err(err) = flux_agent::mcp_bridge::run_stdio_bridge(&endpoint, None) {
                eprintln!("flux: mcp-bridge failed: {err}");
                std::process::exit(1);
            }
            return;
        }
    }

    // Windows: a Flux started by its update waits for the one it replaces to quit (ends it if it
    // doesn't), then deletes its files (flux-update's `install::folder`).
    #[cfg(windows)]
    // SAFETY: the first thing: no other thread reads the environment yet.
    let updated = unsafe { flux_update::install::folder::finish() };
    // Flux's log and crash reports (part 10.6), before anything can print or panic.
    app::log::start();
    #[cfg(unix)]
    raise_open_files_limit();
    #[cfg(windows)]
    set_app_user_model_id();
    // A UI scenario doesn't touch the user's plugins, their data and logs (as it doesn't touch
    // the settings): unless given, they live in a fresh temporary folder.
    #[cfg(feature = "scenario")]
    if std::env::var_os("FLUX_SCENARIO").is_some()
        && std::env::var_os("FLUX_PLUGINS_HOME").is_none()
    {
        let home =
            std::env::temp_dir().join(format!("flux-scenario-plugins-{}", std::process::id()));
        // SAFETY: nothing else runs yet: no thread reads the environment.
        unsafe { std::env::set_var("FLUX_PLUGINS_HOME", home) };
    }
    // Nor the user's secrets: plugins' secrets go to a plain JSON file in the plugins' folder,
    // which a scenario can read and fill.
    #[cfg(feature = "scenario")]
    if std::env::var_os("FLUX_SCENARIO").is_some()
        && std::env::var_os("FLUX_PLUGIN_SECRETS_FILE").is_none()
        && let Some(home) = std::env::var_os("FLUX_PLUGINS_HOME")
    {
        let file = PathBuf::from(home).join("secrets.json");
        // SAFETY: as above.
        unsafe { std::env::set_var("FLUX_PLUGIN_SECRETS_FILE", file) };
    }
    // `flux [paths...]`: a directory among the arguments is the project root; files go into tabs.
    // Paths are absolute: tabs are compared by path, and files with the same name are told apart by
    // path.
    let args: Vec<PathBuf> = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .map(|path| absolute(&path).unwrap_or(path))
        .collect();
    let (dirs, paths): (Vec<_>, Vec<_>) = args.into_iter().partition(|path| path.is_dir());
    // Windows (part 10.9): with Flux already running, this launch hands it the folders and files
    // and ends, as macOS sends them to the running app.
    // After an update the old Flux is gone by now: a Flux that takes the launch is one the user
    // started meanwhile. The update's log says which way it went.
    #[cfg(windows)]
    {
        let handed =
            app::second_launch::hand_over(&dirs.iter().chain(&paths).cloned().collect::<Vec<_>>());
        if updated {
            flux_update::install::folder::log_line(if handed {
                "handed the launch to a running Flux: this one ends"
            } else {
                "no other Flux running: opening the windows"
            });
        }
        if handed {
            return;
        }
    }
    let root = project_root(dirs);
    i18n::init();
    // Compiled WebAssembly grammars of plugins: next to the compiled plugins' components.
    flux_syntax::set_wasm_cache_dir(flux_plugin::paths::cache_dir().with_file_name("grammars"));
    // The pictures of agents' transcripts live on disk, not in memory (release 0.9.0, «heap»).
    flux_agent::picture_store::set_spill_dir(
        flux_plugin::paths::cache_dir().with_file_name("transcript-pictures"),
    );

    let app = Application::new().with_assets(base::icons::Assets);
    // Folders and files macOS asks to open (the Dock menu's recent folders, a folder dropped on the
    // Dock icon): they may come right after the launch, before the windows have opened.
    let urls = app::open_urls::listen(&app);
    app.run(move |cx: &mut App| {
        cx.set_global(Theme::native(base::theme::Appearance::Dark));
        editor::bind_keys(cx);
        workspace::init(cx);
        base::input::init(cx);
        base::input_dialog::init(cx);
        base::picker::init(cx);
        search::command_palette::init(cx);
        base::context_menu::init(cx);
        search::file_finder::init(cx);
        project::file_tree::init(cx);
        base::find_bar::init(cx);
        editor::go_to_line::init(cx);
        search::project_search::init(cx);
        init_profile(cx);
        // Animations on or off, the hover and press fades with them (2026-10-28).
        base::motion::apply(cx);
        // The interface language, the theme and the icons as the settings choose them, from
        // the plugins that bring them (stage 8.3): before any window opens.
        i18n::apply_choice(base::settings::appearance(cx).language);
        workspace::init_contributions(cx);
        search::quick_switch::init(cx);
        base::dialog::init(cx);
        frame::settings_view::init(cx);
        app::menu::init(cx);
        editor::lsp::init(cx);
        editor::diagnostics::init(cx);
        editor::completion::init(cx);
        editor::hover::init(cx);
        editor::navigation::init(cx);
        terminal::init(cx);
        git::init(cx);
        editor::git_gutter::init(cx);
        git::commit_panel::init(cx);
        git::push_dialog::init(cx);
        editor::diff_view::init(cx);
        git::branches_popup::init(cx);
        git::branch_dialogs::init(cx);
        git::sync::init(cx);
        git::compare_dialog::init(cx);
        git::commit_details::init(cx);
        git::log_actions::init(cx);
        git::stash_panel::init(cx);
        git::conflicts_dialog::init(cx);
        editor::merge_view::init(cx);
        git::log::init(cx);
        git::window::init(cx);
        frame::notifications_panel::init(cx);
        git::rebase_dialog::init(cx);
        workspace::init_plugin_host(cx);
        plugins::plugin_services::init(cx);
        plugins::view::init(cx);
        plugins::dialog::init(cx);
        init_subsystems(cx);
        app::system_shortcuts::init(cx);
        media::image_view::init(cx);
        frame::editor_menu::init(cx);
        editor::code_actions::init(cx);
        base::prompt_input::init(cx);
        plugins::manager::init(cx);
        plugins::settings::init(cx);
        project::task_contexts::init(cx);
        workspace::init_zoom(cx);
        project::popup::init(cx);
        search::command_usage::init(cx);
        editor::markdown_preview::init(cx);
        editor::wrap::init(cx);
        editor::settings::init(cx);
        editor::scrollbar::init(cx);
        editor::lsp::status::init(cx);
        workspace::init_lsp_settings(cx);
        workspace::settings_file::init(cx);
        app::feedback::init(cx);
        app::log::init(cx);
        welcome::init(cx);
        app::updates::init(cx);
        app::memory_status::init(cx);
        app::update_notes::init(cx);

        // Restore windows or open the first-launch guide.
        workspace::Workspace::observe_projects(cx);
        let _window = welcome::startup(root, paths, cx).expect("failed to open window");
        startup_metrics(started, _window, cx);
        // Windows: a Flux started by its update brings its window to the front — the Flux that
        // started it has exited, and the system leaves a window nobody clicked behind the others;
        // `cx.activate` below does nothing there, the window's activation pushes through.
        #[cfg(windows)]
        if updated {
            _window
                .update(cx, |_, window, _| window.activate_window())
                .ok();
            flux_update::install::folder::log_line("the window is open: brought to the front");
        }
        app::open_urls::run(urls, cx);
        // The recent projects for the Dock menu, also those opened before Flux reported them.
        project::recent::tell_the_system(cx);
        #[cfg(feature = "scenario")]
        app::scenario::run(_window, cx);

        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        // A scenario in the background doesn't take the keyboard from the app the user works
        // in (`FLUX_SCENARIO_BACKGROUND`).
        #[cfg(feature = "scenario")]
        let activate = !app::scenario::background();
        #[cfg(not(feature = "scenario"))]
        let activate = true;
        if activate {
            cx.activate(true);
        }
    });
}

/// Registers coding agents, system power hooks, and the agent views/hub.
fn init_profile(cx: &mut App) {
    base::settings::init(cx);
    flux_base::membership::init(cx);
    base::telemetry::init(cx);
    base::theme::apply_fonts(cx);
}

fn startup_metrics(start: std::time::Instant, handle: gpui::AnyWindowHandle, cx: &mut App) {
    use base::telemetry::{self, EventValue::*, Metric, ThemeMode, UiLocale};
    telemetry::record_value(
        Metric::StartupMsBucket,
        match start.elapsed().as_millis() {
            0..=299 => StartupLt300ms,
            300..=699 => Startup300To700ms,
            700..=1499 => Startup700msTo1500ms,
            1500..=3000 => Startup1500msTo3s,
            _ => StartupGt3s,
        },
    );
    let _ = handle.update(cx, |_, window, cx| {
        let locale = match i18n::lang_code() {
            "ru" => UiLocale::Ru,
            "en" => UiLocale::En,
            _ => UiLocale::Other,
        };
        let mode = if Theme::get(cx).appearance == base::theme::Appearance::Dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        let display_scale = window.scale_factor() / window.ui_scale().max(0.1);
        telemetry::update_system_ui(
            locale,
            (base::settings::ui_scale(cx) * 100.).round() as u16,
            mode,
            (display_scale * 100.).round() as u16,
            cx.displays().len().min(255) as u8,
        );
    });
}

fn init_agents(cx: &mut App) {
    base::agent_registry::init(cx);
    agents::init(cx);
    workspace::init_guard(cx);
    app::power::init(cx);
    workspace::init_agent_hub_host();
    agents::hub::init(cx);
    agents::region_status::init(cx);
    agents::console::init(cx);
    agents::composer::init(cx);
    agents::transcript::init(cx);
    agents::history::init(cx);
    agents::cards::init(cx);
    agents::diff::init(cx);
    agents::actions::init(cx);
}

/// Registers automation workspace hooks, background service, and visual editor.
fn init_flows(cx: &mut App) {
    workspace::init_flow_workspace_host();
    flows::service::init(cx);
    flows::view::init(cx);
}

fn init_subsystems(cx: &mut App) {
    init_agents(cx);
    init_flows(cx);
    run::actions::init(cx);
}

/// Windows: Flux's AppUserModelID, the one its Start menu shortcut carries (the installer,
/// `scripts/windows/flux.iss`): the taskbar groups Flux's windows under the pinned shortcut, and
/// notifications are shown as Flux's. Set before any window opens.
#[cfg(windows)]
fn set_app_user_model_id() {
    let id: Vec<u16> = "Flux.Flux".encode_utf16().chain([0]).collect();
    // SAFETY: a NUL-terminated wide string that outlives the call (the system copies it).
    let result = unsafe {
        windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(id.as_ptr())
    };
    if result < 0 {
        log::warn!("SetCurrentProcessExplicitAppUserModelID failed: {result:#x}");
    }
}

/// macOS starts an app with room for 256 open files (`launchctl limit maxfiles`): a few projects'
/// git, file watchers, language servers, plugins and Claude sessions ran out of it — "Too many open
/// files" (0.6.2). Flux takes what the system lets a process have; the programs it starts inherit
/// it.
#[cfg(unix)]
fn raise_open_files_limit() {
    /// macOS refuses more than `OPEN_MAX` (`getrlimit(2)`: use `min(OPEN_MAX, rlim_max)`).
    #[cfg(target_os = "macos")]
    const OPEN_MAX: libc::rlim_t = 10_240;
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: the call fills the struct it is given.
    if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) } != 0 {
        return;
    }
    #[cfg(target_os = "macos")]
    let wanted = limit.rlim_max.min(OPEN_MAX);
    #[cfg(not(target_os = "macos"))]
    let wanted = limit.rlim_max;
    if limit.rlim_cur >= wanted {
        return;
    }
    let before = limit.rlim_cur;
    limit.rlim_cur = wanted;
    // SAFETY: as above; only the soft limit changes, within the hard one.
    if unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &limit) } == 0 {
        log::info!("open files: up to {wanted} (was {before})");
    } else {
        log::warn!(
            "open files: staying at {before}: {}",
            std::io::Error::last_os_error()
        );
    }
}

/// Project root: the directory from the arguments; without one, the nearest ancestor of the current
/// directory that contains a repository (`.git`, etc.), otherwise the current directory itself. If
/// not launched from a terminal (the current directory is `/`), there is no project: the projects
/// open when Flux quit come back instead (a scenario pretends so with `FLUX_SCENARIO_FINDER`).
///
/// On Windows only the arguments count (0.4.1): Flux has no command in a terminal there, and the
/// Start menu, the taskbar, the installer and updates start it in a folder nobody chose
/// (System32, Flux's own folder) — taken for a project, it hid the projects open at the last quit.
fn project_root(dirs: Vec<PathBuf>) -> Option<PathBuf> {
    let mut dirs = dirs.into_iter();
    let root = match dirs.next() {
        Some(dir) => {
            log::info!("launch: the project {} from the arguments", dir.display());
            dir
        }
        None => {
            #[cfg(feature = "scenario")]
            if app::scenario::launched_from_finder() {
                return None;
            }
            let cwd = std::env::current_dir().ok()?;
            if cfg!(windows) || cwd.parent().is_none() {
                log::info!("launch: no project folder, the projects open at the last quit");
                return None;
            }
            let root = find_vcs_root(&cwd).unwrap_or(cwd);
            log::info!(
                "launch: the project {} from the current directory",
                root.display()
            );
            root
        }
    };
    for extra in dirs {
        eprintln!(
            "flux: {}: one project folder per window, skipped",
            extra.display()
        );
    }
    Some(flux_platform::path_style::canonicalize(&root).unwrap_or(root))
}

/// Flux compiles the window shaders as it starts (gpui's `runtime_shaders`), so a mistake in the
/// HLSL would leave Windows windows without frames; nothing else builds them. Windows CI compiles
/// all of them here.
#[cfg(all(test, windows))]
#[test]
fn the_windows_shaders_compile() {
    gpui::compile_all_shaders().unwrap();
}
