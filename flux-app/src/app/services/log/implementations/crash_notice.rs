use std::cell::RefCell;
#[cfg(feature = "scenario")]
use std::fs::OpenOptions;
use std::fs::{self, File};
#[cfg(feature = "scenario")]
use std::io::Write as _;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui::{App, Context, Window, actions};

use crate::app::actions::{ReportCrash, RevealCrash};
use crate::app::feedback;
use crate::app::services::log::{
    Crash, LIVE, clip, file, first_line, mark_offered, read_report, take_unreported_crash,
};
use crate::base::notifications::Notification;
use crate::i18n::tr;
use crate::workspace::Workspace;

actions!(
    help,
    [
        /// Help → Show Log in Finder: the logs' folder with `flux.log` selected.
        ShowLog,
    ]
);

/// The notice of an earlier crash waits a moment after the first window opens: the window is
/// drawn, the card comes in.
const STARTUP_OFFER_DELAY: Duration = Duration::from_millis(800);

/// A panic Flux survives is offered after this long: a crash would have ended Flux by then (the
/// next launch offers it instead).
const LIVE_OFFER_DELAY: Duration = Duration::from_secs(1);

pub fn init(cx: &mut App) {
    cx.on_action(|_: &ShowLog, cx| show_log(cx));
    cx.on_action(|action: &ReportCrash, cx| {
        let crash = read_report(&action.file);
        feedback::report_bug(crash.as_ref(), cx);
    });
    cx.on_action(|action: &RevealCrash, cx| reveal(&action.file, cx));

    // A crash of an earlier run: once the first window is up.
    if let Some(crash) = take_unreported_crash() {
        flux_base::telemetry::record_crash(flux_base::telemetry::ErrorReason::Panic);
        let pending = Rc::new(RefCell::new(Some(crash)));
        cx.observe_new(
            move |_: &mut Workspace, _: Option<&mut Window>, cx: &mut Context<Workspace>| {
                let Some(crash) = pending.borrow_mut().take() else {
                    return;
                };
                cx.spawn(async move |workspace, cx| {
                    cx.background_executor().timer(STARTUP_OFFER_DELAY).await;
                    workspace
                        .update(cx, |workspace, cx| {
                            workspace.notify(notice(&crash, true), cx)
                        })
                        .ok();
                })
                .detach();
            },
        )
        .detach();
    }

    // A panic of this run that Flux survives.
    let (sender, mut reports) = mpsc::unbounded();
    if LIVE.set(sender).is_ok() {
        cx.spawn(async move |cx| {
            while let Some(path) = reports.next().await {
                cx.background_executor().timer(LIVE_OFFER_DELAY).await;
                if !mark_offered(&path) {
                    continue;
                }
                if let Some(crash) = read_report(&path) {
                    flux_base::telemetry::record_crash(flux_base::telemetry::ErrorReason::Panic);
                    cx.update(|cx| offer(notice(&crash, false), cx)).ok();
                }
            }
        })
        .detach();
    }

    #[cfg(feature = "scenario")]
    scenario_panic(cx);
}

// --- In the app ---

/// The notice of a crash: an error card that stays, with Report a Bug… and Show in Finder.
/// `quit`: Flux ended with it (an earlier run's crash), else Flux survived it.
pub(in crate::app::services::log) fn notice(crash: &Crash, quit: bool) -> Notification {
    let title = if quit {
        tr("Flux quit unexpectedly")
    } else {
        tr("Flux ran into an error")
    };
    let time = crash.time.get(..16).unwrap_or(&crash.time);
    let message = first_line(&crash.message);
    let mut body = clip(message, 240).to_string();
    if body.len() < message.len() {
        body.push('…');
    }
    Notification::error(title)
        .body(format!("{time} · {body}"))
        .action(
            tr("Report a Bug…"),
            ReportCrash {
                file: crash.file.clone(),
            },
        )
        .action(
            tr("Show in Finder"),
            RevealCrash {
                file: crash.file.clone(),
            },
        )
}

/// In the active Flux window, or the first one.
pub(in crate::app::services::log) fn offer(notification: Notification, cx: &mut App) {
    let window = cx
        .active_window()
        .into_iter()
        .chain(cx.windows())
        .find_map(|window| window.downcast::<Workspace>());
    if let Some(window) = window {
        window
            .update(cx, |workspace, _, cx| workspace.notify(notification, cx))
            .ok();
    }
}

/// Help → Show Log in Finder: this run's log selected (the folder and an empty log made if
/// they're missing).
fn show_log(cx: &mut App) {
    let path = file();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if !path.exists() {
        let _ = File::create(&path);
    }
    reveal(&path, cx);
}

/// Finder with `path` selected — in a scenario with `FLUX_SCENARIO_OPEN_URL`, a line
/// `reveal <path>` in that file instead (no Finder window over the author's).
fn reveal(path: &Path, cx: &mut App) {
    #[cfg(feature = "scenario")]
    if let Some(file) = std::env::var_os("FLUX_SCENARIO_OPEN_URL") {
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(file) {
            let _ = writeln!(file, "reveal {}", path.display());
        }
        return;
    }
    cx.reveal_path(path);
}

/// `FLUX_SCENARIO_PANIC`: `1` — a panic on the main thread a moment after the start (from a gpui
/// task, as a real one: Flux quits); `thread` — on a worker thread (Flux survives it).
#[cfg(feature = "scenario")]
fn scenario_panic(cx: &mut App) {
    let Some(how) = std::env::var("FLUX_SCENARIO_PANIC")
        .ok()
        .filter(|how| !how.is_empty())
    else {
        return;
    };
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(Duration::from_millis(1500))
            .await;
        if how == "thread" {
            let _ = std::thread::Builder::new()
                .name("flux-scenario-worker".into())
                .spawn(|| panic!("FLUX_SCENARIO_PANIC: a worker thread's panic"));
        } else {
            let _: Result<(), _> =
                cx.update(|_| panic!("FLUX_SCENARIO_PANIC: a crash on the main thread"));
        }
    })
    .detach();
}
