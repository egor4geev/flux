use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use gpui::{App, PromptButton, PromptHandle, PromptLevel, RenderablePromptHandle, Window};

use crate::app::services::scenario::capture_later;

/// At a `shot:` marker and at a dialog: gives time to capture the window from outside.
pub(in crate::app::services::scenario) const SHOT_PAUSE: Duration = Duration::from_millis(1500);

pub(in crate::app::services::scenario) static ANSWERS: Mutex<VecDeque<usize>> =
    Mutex::new(VecDeque::new());

static PROMPTS: AtomicUsize = AtomicUsize::new(0);

/// The Flux dialog, answered by itself: the screenshot shows the question with the chosen button
/// focused.
pub(in crate::app::services::scenario) fn auto_prompt(
    level: PromptLevel,
    message: &str,
    detail: Option<&str>,
    buttons: &[PromptButton],
    handle: PromptHandle,
    window: &mut Window,
    cx: &mut App,
) -> RenderablePromptHandle {
    let mut shot = None;
    let mut choose = |dialog: &crate::base::dialog::Dialog| {
        let last = dialog.buttons.len().saturating_sub(1);
        let answer = ANSWERS
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(last)
            .min(last);
        let label = dialog
            .buttons
            .get(answer)
            .map_or("?", |button| button.label.as_ref());
        let number = PROMPTS.fetch_add(1, Ordering::Relaxed) + 1;
        println!("PROMPT {} -> {label}", dialog.title);
        println!("SHOT prompt-{number}");
        shot = Some(format!("prompt-{number}"));
        (answer, SHOT_PAUSE)
    };
    let prompt = crate::base::dialog::build_with(
        level,
        message,
        detail,
        buttons,
        handle,
        Some(&mut choose),
        window,
        cx,
    );
    if let Some(name) = shot {
        cx.spawn(async move |cx| capture_later(name, cx)).detach();
    }
    prompt
}
