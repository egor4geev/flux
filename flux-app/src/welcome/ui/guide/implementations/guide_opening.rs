use std::path::PathBuf;
use std::time::Duration;

use gpui::{
    AnyWindowHandle, App, AppContext as _, Bounds, TitlebarOptions, WindowBounds, WindowHandle,
    WindowOptions, point,
};

use crate::base::components as ui;
use crate::i18n::tr;
use crate::welcome::ui::guide::{
    Slide, Start, WelcomeGuide, free_room, front_display, window_size,
};
use crate::welcome::ui::whats_new;
use crate::workspace;

/// On the first launch with a project, the guide waits for the project's window to draw (as
/// JetBrains IDEs wait before their tour).
const GUIDE_DELAY: Duration = Duration::from_millis(1000);

/// The windows Flux starts with (part 10.1), and the guide: on the first launch from the Dock (no
/// project on the command line) the guide alone — the start screen opens when it closes; on the
/// first launch with a project, the project's window and the guide over it a moment later; after an
/// update, What's New. A scenario opens the guide at once with `FLUX_SCENARIO_WELCOME=<slide>` (or
/// `whats-new`). Returns the window in front.
pub fn startup(
    root: Option<PathBuf>,
    files: Vec<PathBuf>,
    cx: &mut App,
) -> Option<AnyWindowHandle> {
    let first_launch = crate::base::settings::first_run();
    // The version running now is written down every time: What's New compares with it.
    let updated = whats_new::after_update(cx);
    #[cfg(feature = "scenario")]
    let scenario = std::env::var("FLUX_SCENARIO_WELCOME")
        .ok()
        .map(|id| match id.as_str() {
            "whats-new" => Start::WhatsNew,
            id => Start::Slide(Slide::from_id(id).unwrap_or(Slide::Welcome)),
        });
    #[cfg(not(feature = "scenario"))]
    let scenario: Option<Start> = None;
    if first_launch
        && scenario.is_none()
        && root.is_none()
        && files.is_empty()
        && let Some(guide) = open_window(Start::Slide(Slide::Welcome), true, cx)
    {
        return Some(guide.into());
    }
    let window = workspace::open_startup_windows(root, files, cx)?;
    // Over the project's window once it has drawn and settled in front (a scenario's sooner: its
    // steps start 1.5 s after the launch).
    let (start, delay) = match scenario {
        Some(start) => (Some(start), Duration::from_millis(300)),
        None if first_launch => (Some(Start::Slide(Slide::Welcome)), GUIDE_DELAY),
        None if updated => (Some(Start::WhatsNew), GUIDE_DELAY),
        None => (None, GUIDE_DELAY),
    };
    if let Some(start) = start {
        cx.spawn(async move |cx| {
            cx.background_executor().timer(delay).await;
            cx.update(|cx| open_window(start, first_launch && scenario.is_none(), cx))
                .ok();
        })
        .detach();
    }
    Some(window.into())
}

/// Opens the guide where `start` says, or brings the open one forward there.
pub fn open(start: Start, cx: &mut App) -> Option<WindowHandle<WelcomeGuide>> {
    open_window(start, false, cx)
}

/// The guide's window, if it is open.
fn guide_window(cx: &App) -> Option<WindowHandle<WelcomeGuide>> {
    cx.windows()
        .into_iter()
        .find_map(|window| window.downcast::<WelcomeGuide>())
}

/// Opens the guide (or brings it forward); `first_launch` — it opens by itself on the first launch:
/// `settings.json` is written at once (the guide has been shown — a quit or a crash doesn't bring
/// it back), and closing it early leaves a hint where to find it.
fn open_window(
    start: Start,
    first_launch: bool,
    cx: &mut App,
) -> Option<WindowHandle<WelcomeGuide>> {
    if let Some(handle) = guide_window(cx) {
        handle
            .update(cx, |guide, window, cx| {
                guide.go(start, window, cx);
                window.activate_window();
            })
            .ok();
        return Some(handle);
    }
    if first_launch {
        crate::base::settings::save_file(cx);
    }
    let scale = crate::base::settings::ui_scale(cx);
    // On the screen of the window in front (the one Help was chosen in), in the middle of its free
    // part.
    let display = front_display(cx).or_else(|| cx.primary_display().map(|display| display.id()));
    let room = free_room(display, cx);
    let size = window_size(start.mode(), scale, room.size);
    let bounds = Bounds {
        origin: room.origin
            + point(
                (room.size.width - size.width) / 2.,
                (room.size.height - size.height) / 2.,
            ),
        size,
    };
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(window_title(start).into()),
            appears_transparent: true,
            traffic_light_position: Some(crate::base::ui_scale::traffic_lights(scale)),
        }),
        display_id: display,
        is_resizable: false,
        ..Default::default()
    };
    #[cfg(feature = "scenario")]
    let options = crate::app::scenario::window_options(options);
    let handle = cx
        .open_window(options, |window, cx| {
            ui::apply_window_style(window, cx);
            crate::base::ui_scale::apply(window, cx);
            cx.new(|cx| WelcomeGuide::new(start, first_launch, window, cx))
        })
        .map_err(|error| eprintln!("flux: can't open the welcome guide: {error}"))
        .ok()?;
    #[cfg(feature = "scenario")]
    crate::app::scenario::window_opened(handle.into());
    Some(handle)
}

/// The OS title of the window (the Window menu, Mission Control).
pub(in crate::welcome::ui::guide) fn window_title(start: Start) -> &'static str {
    match start {
        Start::Slide(_) => tr("Welcome to Flux"),
        Start::WhatsNew => tr("What's New in Flux"),
    }
}
