use std::time::Duration;

use gpui::{AnyWindowHandle, AsyncApp, Modifiers};

use crate::app::services::scenario::{HEADLESS_FRAME, STEP_PAUSE, window_point};

/// `drag-files:x,y=/a,/b`: files from Finder enter the window and are held at `x, y`.
pub(in crate::app::services::scenario) fn drag_files(
    step: &str,
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
) -> Duration {
    use gpui::{ExternalPaths, FileDropEvent, PlatformInput};
    let (point, paths) = step.split_once('=').unwrap_or((step, ""));
    let Some(position) = window_point(point) else {
        println!("BAD STEP drag-files:{step}: x,y=/path,/path");
        return STEP_PAUSE;
    };
    let paths = ExternalPaths::new(paths.split(',').map(std::path::PathBuf::from));
    let dispatched = window
        .update(cx, |_, window, cx| {
            let entered = FileDropEvent::Entered { position, paths };
            window.dispatch_event(PlatformInput::FileDrop(entered), cx);
            let pending = FileDropEvent::Pending { position };
            window.dispatch_event(PlatformInput::FileDrop(pending), cx);
        })
        .is_ok();
    println!(
        "DRAG-FILES {step} -> {}",
        if dispatched { "held" } else { "no window" }
    );
    STEP_PAUSE
}

/// `drop-files:x,y`: the files held by `drag-files:` are dropped at `x, y`. gpui turns
/// `FileDropEvent::Submit` into this mouse up after activating the app; the step leaves the app
/// as it is.
pub(in crate::app::services::scenario) fn drop_files(
    point: &str,
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
) -> Duration {
    use gpui::{FileDropEvent, MouseButton, MouseUpEvent, PlatformInput};
    let Some(position) = window_point(point) else {
        println!("BAD STEP drop-files:{point}: x,y");
        return STEP_PAUSE;
    };
    let dispatched = window
        .update(cx, |_, window, cx| {
            let up = MouseUpEvent {
                button: MouseButton::Left,
                position,
                modifiers: Modifiers::default(),
                click_count: 1,
            };
            window.dispatch_event(PlatformInput::MouseUp(up), cx);
            window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Exited), cx);
        })
        .is_ok();
    println!(
        "DROP-FILES {point} -> {}",
        if dispatched { "dropped" } else { "no window" }
    );
    STEP_PAUSE
}

/// `right-click:x,y`: the mouse moves to `x, y` (window points, as `click:`) and its right button
/// goes down and up there, as gpui's events to the scenario's window. Not through AppKit's queue
/// as `click:`: an `NSEvent` made by `mouseEventWithType:` has no button number, which gpui reads
/// the button from — a right mouse down came as the left button's (a click, the hover bar), never
/// a menu. `shift-click:` comes the same way with the left button and ⇧, `double-click:` with the
/// left button twice; `move:` only moves the mouse — AppKit gives a window behind others no moves.
/// `None` — the step is another one.
pub(in crate::app::services::scenario) fn pointer_step(
    step: &str,
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
) -> Option<Duration> {
    use gpui::{MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput};
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    let alt = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    let (kind, point) = step.split_once(':')?;
    let (button, modifiers, clicks) = match kind {
        "move" => (MouseButton::Left, Modifiers::default(), 0),
        "right-click" => (MouseButton::Right, Modifiers::default(), 1),
        "double-click" => (MouseButton::Left, Modifiers::default(), 2),
        "shift-click" => (MouseButton::Left, shift, 1),
        "alt-click" => (MouseButton::Left, alt, 1),
        _ => return None,
    };
    let Some(point) = window_point(point) else {
        println!("BAD STEP {step}: x,y");
        return Some(STEP_PAUSE);
    };
    let sent = window.update(cx, |_, window, cx| {
        let position = point * (1. / window.ui_scale());
        window.dispatch_event(
            PlatformInput::MouseMove(MouseMoveEvent {
                position,
                pressed_button: None,
                modifiers,
            }),
            cx,
        );
        for click_count in 1..=clicks {
            window.dispatch_event(
                PlatformInput::MouseDown(MouseDownEvent {
                    button,
                    position,
                    modifiers,
                    click_count,
                    first_mouse: false,
                }),
                cx,
            );
            window.dispatch_event(
                PlatformInput::MouseUp(MouseUpEvent {
                    button,
                    position,
                    modifiers,
                    click_count,
                }),
                cx,
            );
        }
    });
    println!(
        "{} -> {}",
        step.to_uppercase(),
        if sent.is_ok() { "sent" } else { "no window" }
    );
    Some(STEP_PAUSE)
}

/// `shift-drag:x1,y1,x2,y2`: the left button goes down with ⇧ at the first point, moves to the
/// second in steps and goes up there — gpui's events to the scenario's window.
pub(in crate::app::services::scenario) fn shift_drag(
    step: &str,
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
) -> Duration {
    use gpui::{MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput};
    let numbers: Vec<f32> = step.split(',').filter_map(|n| n.parse().ok()).collect();
    let [x1, y1, x2, y2] = numbers[..] else {
        println!("BAD STEP shift-drag:{step}: x1,y1,x2,y2");
        return STEP_PAUSE;
    };
    let modifiers = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    let sent = window.update(cx, |_, window, cx| {
        let scale = 1. / window.ui_scale();
        let at = |x: f32, y: f32| gpui::point(gpui::px(x), gpui::px(y)) * scale;
        window.dispatch_event(
            PlatformInput::MouseDown(MouseDownEvent {
                button: MouseButton::Left,
                position: at(x1, y1),
                modifiers,
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        let steps = 8;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            window.dispatch_event(
                PlatformInput::MouseMove(MouseMoveEvent {
                    position: at(x1 + (x2 - x1) * t, y1 + (y2 - y1) * t),
                    pressed_button: Some(MouseButton::Left),
                    modifiers,
                }),
                cx,
            );
        }
        window.dispatch_event(
            PlatformInput::MouseUp(MouseUpEvent {
                button: MouseButton::Left,
                position: at(x2, y2),
                modifiers,
                click_count: 1,
            }),
            cx,
        );
    });
    println!(
        "SHIFT-DRAG {step} -> {}",
        if sent.is_ok() { "sent" } else { "no window" }
    );
    STEP_PAUSE
}

/// `scroll:x,y=-600*40`: the wheel at `x, y` — that many events of that many pixels, a frame
/// apart (negative: up, towards the start), as a fast flick on the trackpad; `x,y=h600*4` — sideways
/// (negative: left).
pub(in crate::app::services::scenario) fn scroll_at(
    step: &str,
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
) -> Duration {
    use gpui::{PlatformInput, ScrollDelta, ScrollWheelEvent, TouchPhase};
    let (point, amount) = step.split_once('=').unwrap_or((step, ""));
    let (delta, count) = amount.split_once('*').unwrap_or((amount, "1"));
    let (sideways, delta) = match delta.strip_prefix('h') {
        Some(delta) => (true, delta),
        None => (false, delta),
    };
    let (Some(point), Ok(delta), Ok(count)) = (
        window_point(point),
        delta.parse::<f32>(),
        count.parse::<u32>(),
    ) else {
        println!("BAD STEP scroll:{step}: x,y=-600*40");
        return STEP_PAUSE;
    };
    let step = step.to_string();
    cx.spawn(async move |cx| {
        for index in 0..count {
            let phase = match index {
                0 => TouchPhase::Started,
                index if index + 1 == count => TouchPhase::Ended,
                _ => TouchPhase::Moved,
            };
            let sent = window.update(cx, |_, window, cx| {
                let event = ScrollWheelEvent {
                    position: point * (1. / window.ui_scale()),
                    // gpui's wheel: a positive delta scrolls towards the start.
                    delta: ScrollDelta::Pixels(if sideways {
                        gpui::point(gpui::px(-delta), gpui::px(0.))
                    } else {
                        gpui::point(gpui::px(0.), gpui::px(-delta))
                    }),
                    modifiers: Modifiers::default(),
                    touch_phase: phase,
                };
                window.dispatch_event(PlatformInput::ScrollWheel(event), cx);
            });
            if sent.is_err() {
                println!("SCROLL {step} -> no window");
                return;
            }
            cx.background_executor().timer(HEADLESS_FRAME).await;
        }
        // A list doesn't stop the wheel's propagation: the frame log tells whether it scrolled.
        println!("SCROLL {step} -> sent");
    })
    .detach();
    STEP_PAUSE + HEADLESS_FRAME * count * 2
}

/// `pinch:x,y=0.5`: a pinch at `x, y` that magnifies by 0.5 in all — its start, the magnification
/// in steps of equal ratio a frame apart (the picture redraws between them, as under the
/// fingers), its end.
pub(in crate::app::services::scenario) fn pinch_at(
    step: &str,
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
) -> Duration {
    use gpui::{PinchEvent, PlatformInput, TouchPhase};
    const PINCH_STEPS: usize = 8;
    let (point, magnification) = step.split_once('=').unwrap_or((step, ""));
    let magnification = magnification
        .parse::<f32>()
        .ok()
        .filter(|magnification| magnification.is_finite() && *magnification > -1.);
    let (Some(point), Some(magnification)) = (window_point(point), magnification) else {
        println!("BAD STEP pinch:{step}: x,y=0.5");
        return STEP_PAUSE;
    };
    let delta = (1. + magnification).powf(1. / PINCH_STEPS as f32) - 1.;
    let events: Vec<(TouchPhase, f32)> = std::iter::once((TouchPhase::Started, 0.))
        .chain(std::iter::repeat_n((TouchPhase::Moved, delta), PINCH_STEPS))
        .chain(std::iter::once((TouchPhase::Ended, 0.)))
        .collect();
    let count = events.len() as u32;
    let step = step.to_string();
    cx.spawn(async move |cx| {
        let mut handled = Some(true);
        for (phase, delta) in events {
            let result = window.update(cx, |_, window, cx| {
                // Window points, as the platform gives them: the window's pixels at its scale.
                let event = PinchEvent {
                    position: point * (1. / window.ui_scale()),
                    delta,
                    modifiers: Modifiers::default(),
                    phase,
                };
                !window
                    .dispatch_event(PlatformInput::Pinch(event), cx)
                    .propagate
            });
            handled = handled.zip(result.ok()).map(|(all, this)| all && this);
            cx.background_executor().timer(HEADLESS_FRAME).await;
        }
        let outcome = match handled {
            Some(true) => "handled",
            Some(false) => "ignored",
            None => "no window",
        };
        println!("PINCH {step} -> {outcome}");
    })
    .detach();
    // The events and the frames between them, with room (a debug build draws a frame slower): the
    // next step comes after the pinch.
    STEP_PAUSE + HEADLESS_FRAME * count * 6
}
