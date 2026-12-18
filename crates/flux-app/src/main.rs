// Windows: a windowed app — no console window comes up with it. Debug builds keep theirs: the log
// echoes there.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod agents;
mod app;
mod base;
mod editor;
mod flows;
mod frame;
mod git;
mod i18n;
mod media;
mod plugins;
mod project;
mod search;
mod terminal;
mod welcome;
mod workspace;

// Old module paths for `workspace.rs` and `workspace/`, which another change splits in parallel (0.9.0
// step 1). Removed after the merge.
pub(crate) use crate::agents as claude;
pub(crate) use crate::agents::actions as claude_actions;
pub(crate) use crate::agents::chat as claude_chat;
pub(crate) use crate::agents::composer as claude_composer;
pub(crate) use crate::agents::console as claude_console;
pub(crate) use crate::agents::diff as claude_diff;
pub(crate) use crate::agents::history as claude_history;
pub(crate) use crate::agents::region_status;
pub(crate) use crate::agents::session as claude_session;
pub(crate) use crate::agents::status as claude_status;
pub(crate) use crate::agents::tools as claude_tools;
pub(crate) use crate::app::leftovers;
pub(crate) use crate::app::memory_status;
pub(crate) use crate::app::menu as app_menu;
#[cfg(feature = "scenario")]
pub(crate) use crate::app::scenario;
pub(crate) use crate::app::system_shortcuts;
pub(crate) use crate::app::updates;
pub(crate) use crate::base::agent_registry;
pub(crate) use crate::base::badge;
pub(crate) use crate::base::context_menu;
pub(crate) use crate::base::dialog;
pub(crate) use crate::base::find_bar;
pub(crate) use crate::base::icons;
pub(crate) use crate::base::input_dialog;
pub(crate) use crate::base::keymap;
pub(crate) use crate::base::links as plugin_links;
pub(crate) use crate::base::motion;
pub(crate) use crate::base::notification_center;
pub(crate) use crate::base::notifications;
pub(crate) use crate::base::region_guard;
pub(crate) use crate::base::settings;
pub(crate) use crate::base::tab_strip;
pub(crate) use crate::base::theme;
pub(crate) use crate::base::ui;
pub(crate) use crate::base::ui_scale;
pub(crate) use crate::editor::blame;
pub(crate) use crate::editor::code_actions;
pub(crate) use crate::editor::diagnostics;
pub(crate) use crate::editor::diff_view;
pub(crate) use crate::editor::go_to_line;
pub(crate) use crate::editor::lsp;
pub(crate) use crate::editor::lsp::status as lsp_status;
pub(crate) use crate::editor::merge_view;
pub(crate) use crate::editor::navigation;
pub(crate) use crate::flows::service as flow_service;
pub(crate) use crate::flows::view as flows_view;
pub(crate) use crate::frame::editor_menu;
pub(crate) use crate::frame::launchpad;
pub(crate) use crate::frame::notifications_panel;
pub(crate) use crate::frame::settings_view;
pub(crate) use crate::frame::start_screen;
pub(crate) use crate::frame::title_bar;
pub(crate) use crate::git::branch_dialogs;
pub(crate) use crate::git::branches_popup;
pub(crate) use crate::git::commit_panel;
pub(crate) use crate::git::compare_dialog;
pub(crate) use crate::git::conflicts_dialog;
pub(crate) use crate::git::log as git_log;
pub(crate) use crate::git::log_actions;
pub(crate) use crate::git::push_dialog;
pub(crate) use crate::git::rebase_dialog;
pub(crate) use crate::git::stash_panel;
pub(crate) use crate::git::sync as git_sync;
pub(crate) use crate::git::vcs_menu;
pub(crate) use crate::git::window as git_window;
pub(crate) use crate::media::image_popup;
pub(crate) use crate::media::image_view;
pub(crate) use crate::media::now_playing;
pub(crate) use crate::plugins::dialog as plugin_dialog;
pub(crate) use crate::plugins::menus as plugin_menus;
pub(crate) use crate::plugins::picker as plugin_picker;
pub(crate) use crate::plugins::review as plugin_review;
pub(crate) use crate::plugins::suggestions as plugin_suggestions;
pub(crate) use crate::plugins::terminals as plugin_terminals;
pub(crate) use crate::plugins::updates as plugin_updates;
pub(crate) use crate::plugins::view as plugin_view;
pub(crate) use crate::project::file_tree;
pub(crate) use crate::project::popup as project_popup;
pub(crate) use crate::project::recent;
pub(crate) use crate::project::state as project_state;
pub(crate) use crate::project::task_contexts;
pub(crate) use crate::search::command_palette;
pub(crate) use crate::search::file_finder;
pub(crate) use crate::search::project_search;
pub(crate) use crate::search::quick_switch;
pub(crate) use crate::terminal::group as terminal_group;
pub(crate) use crate::terminal::panel as terminal_panel;
pub(crate) use crate::terminal::view as terminal_view;

use std::path::{PathBuf, absolute};

use flux_search::find_vcs_root;

use gpui::{App, Application};

use base::theme::Theme;

fn main() {
    // What syntax trees hold, for the memory report: before anything touches tree-sitter.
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
        cx.set_global(Theme::flux_night());
        base::theme::init_fonts(cx);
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
        base::settings::init(cx);
        // Animations on or off, the hover and press fades with them (2026-10-28).
        base::motion::apply(cx);
        // The interface language, the theme and the icons as the settings choose them, from
        // the plugins that bring them (stage 8.3): before any window opens.
        i18n::apply_choice(base::settings::appearance(cx).language);
        base::contributions::init(cx);
        search::quick_switch::init(cx);
        base::dialog::init(cx);
        frame::settings_view::init(cx);
        app::menu::init(cx);
        editor::lsp::init(cx);
        editor::diagnostics::init(cx);
        editor::completion::init(cx);
        editor::hover::init(cx);
        editor::navigation::init(cx);
        terminal::view::init(cx);
        terminal::search::init(cx);
        terminal::group::init(cx);
        terminal::panel::init(cx);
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
        plugins::init(cx);
        plugins::services::init(cx);
        plugins::view::init(cx);
        plugins::dialog::init(cx);
        base::agent_registry::init(cx);
        agents::init(cx);
        base::region_guard::init(cx);
        agents::hub::init(cx);
        flows::service::init(cx);
        flows::view::init(cx);
        agents::region_status::init(cx);
        app::system_shortcuts::init(cx);
        agents::console::init(cx);
        agents::composer::init(cx);
        agents::transcript::init(cx);
        media::image_view::init(cx);
        agents::history::init(cx);
        agents::cards::init(cx);
        agents::diff::init(cx);
        agents::actions::init(cx);
        frame::editor_menu::init(cx);
        editor::code_actions::init(cx);
        base::prompt_input::init(cx);
        plugins::manager::init(cx);
        plugins::settings::init(cx);
        project::task_contexts::init(cx);
        base::ui_scale::init(cx);
        project::popup::init(cx);
        search::command_usage::init(cx);
        editor::markdown_preview::init(cx);
        editor::wrap::init(cx);
        editor::settings::init(cx);
        editor::scrollbar::init(cx);
        editor::lsp::status::init(cx);
        editor::lsp::settings::init(cx);
        base::settings_file::init(cx);
        app::feedback::init(cx);
        app::log::init(cx);
        welcome::init(cx);
        app::updates::init(cx);
        app::memory_status::init(cx);
        app::update_notes::init(cx);

        // The project of the command line, or the projects open when Flux quit (part 10.1);
        // on the first launch the welcome guide — alone when started from the Dock — and after
        // an update What's New (part 10.7).
        let _window = welcome::startup(root, paths, cx).expect("failed to open window");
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
