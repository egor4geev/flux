use std::time::Duration;

use gpui::{AnyWindowHandle, App, AsyncApp, Keystroke, Modifiers};

use crate::app::services::scenario::{
    ANSWERS, SHOT_PAUSE, TARGET, auto_prompt, background, capture_later, drag_files, drop_files,
    flows_step, frame_log, headless, hub_step, let_the_mouse_through, memory_report_step, pinch_at,
    post_click, post_mouse, pump_frames, request_terminate, right_click, scroll_at, shift_drag,
    target,
};
use crate::base::region_guard;

/// Before the first step: the window has opened and the files from the command line have been read.
const START_DELAY: Duration = Duration::from_millis(1500);

/// After a step: the window has time to redraw.
pub(in crate::app::services::scenario) const STEP_PAUSE: Duration = Duration::from_millis(150);

pub fn run(window: AnyWindowHandle, cx: &mut App) {
    if background() {
        let_the_mouse_through();
    }
    if std::env::var_os("FLUX_SCENARIO_FRAMES").is_some() {
        // Every drawn frame, whoever asked for it: the display link of a window on screen, the
        // headless timer.
        gpui::observe_frames(|window, took| {
            frame_log(&format!("{}\t{}", window.as_u64(), took.as_micros()))
        });
    }
    if headless() {
        pump_frames(cx);
    }
    if let Ok(answers) = std::env::var("FLUX_ANSWERS") {
        let answers = answers
            .split(',')
            .filter_map(|a| a.trim().parse::<usize>().ok());
        ANSWERS.lock().unwrap().extend(answers);
        cx.set_prompt_builder(auto_prompt);
    }
    let Ok(scenario) = std::env::var("FLUX_SCENARIO") else {
        return;
    };
    cx.spawn(async move |cx| {
        cx.background_executor().timer(START_DELAY).await;
        for step in scenario.split_whitespace() {
            let target = current_target(window, cx);
            let pause = run_step(step, target, cx);
            cx.background_executor().timer(pause).await;
        }
        println!("END");
    })
    .detach();
}

/// The window the next step goes to: the [`target`] while it is open, else the first window left
/// (or the one the scenario started with).
fn current_target(start: AnyWindowHandle, cx: &mut AsyncApp) -> AnyWindowHandle {
    let windows = cx.update(|cx| cx.windows()).unwrap_or_default();
    let target = TARGET.lock().unwrap().unwrap_or(start);
    if windows.contains(&target) {
        return target;
    }
    windows.first().copied().unwrap_or(start)
}

/// Executes a step and returns the pause to take after it.
fn run_step(step: &str, window: AnyWindowHandle, cx: &mut AsyncApp) -> Duration {
    if let Some(name) = step.strip_prefix("shot:") {
        println!("SHOT {name}");
        capture_later(name.to_string(), cx);
        return SHOT_PAUSE;
    }
    if let Some(ms) = step.strip_prefix("wait:") {
        return Duration::from_millis(ms.parse().unwrap_or(0));
    }
    if let Some(path) = step.strip_prefix("open-project:") {
        let path = std::path::PathBuf::from(path);
        let dispatched = window
            .update(cx, |_, window, cx| {
                window.dispatch_action(Box::new(crate::workspace::OpenProject(path)), cx)
            })
            .is_ok();
        println!(
            "OPEN-PROJECT {} -> {}",
            &step["open-project:".len()..],
            if dispatched {
                "dispatched"
            } else {
                "no window"
            }
        );
        return STEP_PAUSE;
    }
    if let Some(code) = step.strip_prefix("region:") {
        cx.update(|cx| region_guard::simulate(code, cx)).ok();
        println!("REGION {code}");
        // The answer comes from a background thread.
        return STEP_PAUSE * 2;
    }
    if let Some(number) = step.strip_prefix("window:") {
        let windows = cx.update(|cx| cx.windows()).unwrap_or_default();
        let chosen = number
            .parse::<usize>()
            .ok()
            .and_then(|number| windows.get(number.checked_sub(1)?).copied());
        if let Some(chosen) = chosen {
            target(chosen);
        }
        println!(
            "WINDOW {number} of {} -> {}",
            windows.len(),
            if chosen.is_some() { "chosen" } else { "none" }
        );
        return STEP_PAUSE;
    }
    if let Some(point) = step.strip_prefix("right-click:") {
        return right_click(
            point,
            gpui::MouseButton::Right,
            Modifiers::default(),
            window,
            cx,
        );
    }
    if let Some(point) = step.strip_prefix("shift-click:") {
        let shift = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        return right_click(point, gpui::MouseButton::Left, shift, window, cx);
    }
    if let Some(points) = step.strip_prefix("shift-drag:") {
        return shift_drag(points, window, cx);
    }
    if let Some(point) = step.strip_prefix("click:") {
        let point = point
            .split_once(',')
            .and_then(|(x, y)| Some((x.parse::<f64>().ok()?, y.parse::<f64>().ok()?)));
        let clicked = point.is_some_and(|(x, y)| post_click(x, y));
        println!(
            "CLICK {point:?} -> {}",
            if clicked { "posted" } else { "no window" }
        );
        return STEP_PAUSE;
    }
    if let Some(drag) = step.strip_prefix("drag-files:") {
        return drag_files(drag, window, cx);
    }
    if let Some(point) = step.strip_prefix("drop-files:") {
        return drop_files(point, window, cx);
    }
    if let Some(pinch) = step.strip_prefix("pinch:") {
        return pinch_at(pinch, window, cx);
    }
    if let Some(scroll) = step.strip_prefix("scroll:") {
        return scroll_at(scroll, window, cx);
    }
    if let Some(name) = step.strip_prefix("mark:") {
        println!("MARK {name}");
        frame_log(&format!("MARK {name}"));
        return STEP_PAUSE;
    }
    if let Some(path) = step.strip_prefix("memory-report:") {
        return memory_report_step(path, cx);
    }
    if step == "app-terminate" {
        request_terminate();
        println!("TERMINATE requested");
        return STEP_PAUSE;
    }
    if let Some(call) = step.strip_prefix("hub:") {
        return hub_step(call, cx);
    }
    if let Some(cmd) = step.strip_prefix("flows:") {
        return flows_step(cmd, window, cx);
    }
    if let Some(target) = step.strip_prefix("ui:") {
        // The frame log shows what the click brought: the frames after it until the next mark.
        frame_log(&format!("MARK ui:{target}"));
        return plugin_ui(target, None, window, cx);
    }
    if let Some(target) = step.strip_prefix("ui-submit:") {
        let (target, text) = target.split_once('=').unwrap_or((target, ""));
        return plugin_ui(target, Some(text.to_string()), window, cx);
    }
    if let Some(points) = step
        .strip_prefix("move:")
        .or_else(|| step.strip_prefix("drag:"))
        .or_else(|| step.strip_prefix("press:"))
        .or_else(|| step.strip_prefix("release:"))
    {
        const LEFT_MOUSE_DOWN: usize = 1;
        const LEFT_MOUSE_UP: usize = 2;
        const MOUSE_MOVED: usize = 5;
        const LEFT_MOUSE_DRAGGED: usize = 6;
        let numbers: Vec<f64> = points.split(',').filter_map(|n| n.parse().ok()).collect();
        let events: Vec<(usize, f64, f64)> = match numbers[..] {
            [x, y] if step.starts_with("move:") => vec![(MOUSE_MOVED, x, y)],
            [x, y] if step.starts_with("press:") => vec![(LEFT_MOUSE_DOWN, x, y)],
            [x, y] if step.starts_with("release:") => vec![(LEFT_MOUSE_UP, x, y)],
            [x1, y1, x2, y2] => {
                // The drag in steps, as a hand moves it.
                let steps = 8;
                let mut events = vec![(LEFT_MOUSE_DOWN, x1, y1)];
                events.extend((1..=steps).map(|i| {
                    let t = i as f64 / steps as f64;
                    (LEFT_MOUSE_DRAGGED, x1 + (x2 - x1) * t, y1 + (y2 - y1) * t)
                }));
                events.push((LEFT_MOUSE_UP, x2, y2));
                events
            }
            _ => Vec::new(),
        };
        let posted = !events.is_empty() && post_mouse(&events);
        println!(
            "MOUSE {step} -> {}",
            if posted { "posted" } else { "bad step" }
        );
        return STEP_PAUSE;
    }
    if let Some(name) = step.strip_prefix("action:") {
        let dispatched = window
            .update(cx, |_, window, cx| match cx.build_action(name, None) {
                Ok(action) => {
                    window.dispatch_action(action, cx);
                    true
                }
                Err(_) => false,
            })
            .unwrap_or(false);
        println!(
            "ACTION {name} -> {}",
            if dispatched { "dispatched" } else { "unknown" }
        );
        return STEP_PAUSE;
    }
    let keystrokes = match step.strip_prefix("type:") {
        Some(text) => text.chars().map(typed).collect(),
        None => match Keystroke::parse(step) {
            Ok(keystroke) => vec![keystroke],
            Err(err) => {
                println!("BAD STEP {step}: {err}");
                return STEP_PAUSE;
            }
        },
    };
    let mut handled = true;
    for keystroke in keystrokes {
        handled &= window
            .update(cx, |_, window, cx| press_key(keystroke, window, cx))
            .unwrap_or(false);
    }
    println!(
        "KEY {step} -> {}",
        if handled { "handled" } else { "ignored" }
    );
    STEP_PAUSE
}

/// The key goes down and comes up again, as under a finger: ↵ and Space press a focused control on the way up. With ⌘
/// held, macOS says nothing of the way up.
fn press_key(keystroke: Keystroke, window: &mut gpui::Window, cx: &mut gpui::App) -> bool {
    let up = keystroke.clone();
    let handled = window.dispatch_keystroke(keystroke, cx);
    if !up.modifiers.platform {
        let up = gpui::KeyUpEvent { keystroke: up };
        window.dispatch_event(gpui::PlatformInput::KeyUp(up), cx);
    }
    handled
}

/// `x,y` in window pixels.
pub(in crate::app::services::scenario) fn window_point(
    point: &str,
) -> Option<gpui::Point<gpui::Pixels>> {
    let (x, y) = point.split_once(',')?;
    Some(gpui::point(
        gpui::px(x.parse().ok()?),
        gpui::px(y.parse().ok()?),
    ))
}

/// A click on a plugin's tool window element (or ↵ in its field with `text`), delivered to the
/// plugin as the view would deliver it.
fn plugin_ui(
    target: &str,
    text: Option<String>,
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
) -> Duration {
    use flux_plugin::api::events::{Event, UiEvent, UiInput};
    let mut parts = target.splitn(3, '/');
    let (Some(plugin), Some(tool), Some(element)) = (parts.next(), parts.next(), parts.next())
    else {
        println!("BAD STEP ui:{target}: <plugin>/<window>/<element>");
        return STEP_PAUSE;
    };
    let event = match text {
        Some(text) => UiEvent::Submitted(text),
        None => UiEvent::Clicked,
    };
    let sent = window
        .downcast::<crate::workspace::Workspace>()
        .and_then(|workspace| {
            workspace
                .update(cx, |workspace, _, cx| {
                    workspace.plugins.update(cx, |store, _| {
                        // A window with tabs (API 0.5): `<plugin>/<window>/<key>/<element>` names
                        // an element of the tab `<window>/<key>`.
                        let tabbed = store.plugin(plugin).is_some_and(|state| {
                            state
                                .entry
                                .manifest
                                .tool_window(tool)
                                .is_some_and(|spec| spec.tabs)
                        });
                        let (window, element) = match element.split_once('/') {
                            Some((key, element)) if tabbed => (format!("{tool}/{key}"), element),
                            _ => (tool.to_string(), element),
                        };
                        let input = UiInput {
                            window,
                            element: element.to_string(),
                            event,
                        };
                        store.send_to(plugin, Event::Ui(input))
                    })
                })
                .ok()
        })
        .is_some();
    println!("UI {target} -> {}", if sent { "sent" } else { "no window" });
    STEP_PAUSE
}

/// A keystroke that types the character `c`, like typing on the keyboard without modifiers.
fn typed(c: char) -> Keystroke {
    Keystroke {
        modifiers: Modifiers::default(),
        key: c.to_lowercase().to_string(),
        key_char: Some(c.to_string()),
    }
}
