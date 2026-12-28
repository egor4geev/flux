//! Asking a question: the keys, the queue of a window, answers given by scenarios and tests.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::future::Future;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    App, AppContext as _, AsyncWindowContext, Entity, KeyBinding, PromptButton, PromptHandle,
    PromptLevel, RenderablePromptHandle, Window, WindowId, actions,
};

use crate::api::ButtonRole;
use crate::ui::dialog::{Dialog, DialogAnswer, DialogLayer, Reattach, Request, Ticket};

actions!(
    dialog,
    [
        /// Presses the focused button.
        Confirm,
        /// Presses Cancel.
        Cancel,
        /// Presses the destructive alternative ("Don't Save").
        PressDanger,
        NextButton,
        PreviousButton,
        CopyDetails,
    ]
);

thread_local! {
    /// The dialog [`ask`] is showing: `window.prompt` only carries the title and the labels.
    static PENDING: RefCell<Option<Request>> = const { RefCell::new(None) };
    /// The next `window.prompt` only puts a layer back into gpui's slot.
    pub(in crate::ui::dialog) static REATTACH: RefCell<Option<Reattach>> = const { RefCell::new(None) };
    /// The layer of each window that has dialogs.
    pub(in crate::ui::dialog) static LAYERS: RefCell<HashMap<WindowId, Entity<DialogLayer>>> = RefCell::new(HashMap::new());
}

/// Includes the exit animation. Native views underneath must not take
/// clicks or key events while the prompt owns this window.
pub fn is_open(window: &Window) -> bool {
    LAYERS.with_borrow(|layers| layers.contains_key(&window.window_handle().window_id()))
}

/// Installs the Flux dialog as the window prompt builder: every `window.prompt` is drawn by it.
pub fn init(cx: &mut App) {
    let context = Some("Dialog");
    crate::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("enter", Confirm, context),
            KeyBinding::new("space", Confirm, context),
            KeyBinding::new("escape", Cancel, context),
            KeyBinding::new("cmd-d", PressDanger, context),
            KeyBinding::new("tab", NextButton, context),
            KeyBinding::new("right", NextButton, context),
            KeyBinding::new("shift-tab", PreviousButton, context),
            KeyBinding::new("left", PreviousButton, context),
            KeyBinding::new("cmd-c", CopyDetails, context),
        ],
    );
    cx.set_prompt_builder(build);
}

/// Shows `dialog` over the window; resolves to the answer, `None` if the dialog went away without
/// one (the window closed, Esc in a dialog without Cancel).
pub fn ask(
    dialog: Dialog,
    window: &mut Window,
    cx: &mut App,
) -> impl Future<Output = Option<DialogAnswer>> + use<> {
    let count = dialog.buttons.len();
    let buttons: Vec<PromptButton> = dialog
        .buttons
        .iter()
        .map(|button| match button.role {
            ButtonRole::Cancel => PromptButton::cancel(button.label.clone()),
            _ => PromptButton::new(button.label.clone()),
        })
        .collect();
    let level = dialog.level;
    let title = dialog.title.clone();
    let detail = dialog.message.clone().or(dialog.details.clone());
    let dont_ask_again = Rc::new(Cell::new(false));
    PENDING.with_borrow_mut(|pending| {
        *pending = Some(Request {
            dialog,
            dont_ask_again: dont_ask_again.clone(),
        })
    });
    let receiver = window.prompt(
        level,
        &title,
        detail.as_ref().map(|d| d.as_ref()),
        &buttons,
        cx,
    );
    // Another builder (the scenario auto-responder) leaves the request.
    PENDING.with_borrow_mut(|pending| pending.take());
    async move {
        let button = receiver.await.ok()?;
        (button < count).then(|| DialogAnswer {
            button,
            dont_ask_again: dont_ask_again.get(),
        })
    }
}

/// [`ask`] from an async task of the window.
pub async fn ask_async(dialog: Dialog, cx: &mut AsyncWindowContext) -> Option<DialogAnswer> {
    let answer = cx.update(|window, cx| ask(dialog, window, cx)).ok()?;
    answer.await
}

/// The prompt builder: queues the dialog in the window's layer and gives gpui a ticket for it.
fn build(
    level: PromptLevel,
    message: &str,
    detail: Option<&str>,
    buttons: &[PromptButton],
    handle: PromptHandle,
    window: &mut Window,
    cx: &mut App,
) -> RenderablePromptHandle {
    build_with(level, message, detail, buttons, handle, None, window, cx)
}

/// A prompt builder that answers by itself (UI scenarios): `choose` gives the button and how long
/// the dialog stays on screen before it is pressed.
pub(crate) type AutoAnswer<'a> = &'a mut dyn FnMut(&Dialog) -> (usize, Duration);

#[allow(clippy::too_many_arguments)]
pub fn build_with(
    level: PromptLevel,
    message: &str,
    detail: Option<&str>,
    buttons: &[PromptButton],
    handle: PromptHandle,
    auto: Option<AutoAnswer>,
    window: &mut Window,
    cx: &mut App,
) -> RenderablePromptHandle {
    let window_id = window.window_handle().window_id();
    let layer = LAYERS.with_borrow(|layers| layers.get(&window_id).cloned());
    let layer = match layer {
        Some(layer) => layer,
        None => {
            let layer = cx.new(DialogLayer::new);
            LAYERS.with_borrow_mut(|layers| layers.insert(window_id, layer.clone()));
            window.refresh();
            layer
        }
    };
    let reattach = REATTACH.with_borrow_mut(Option::take);
    let focus = match &reattach {
        Some(Reattach::Exit(focus)) => focus.clone(),
        _ => None,
    };
    let ticket = cx.new(|_| Ticket {
        layer: layer.clone(),
        focus,
    });
    if let Some(Reattach::Exit(_)) = reattach {
        layer.update(cx, |layer, _| layer.exit_ticket = Some(ticket.clone()));
    }
    if reattach.is_none() {
        let request = PENDING
            .with_borrow_mut(|pending| pending.take())
            .unwrap_or_else(|| Request {
                dialog: Dialog::from_prompt(level, message, detail, buttons),
                dont_ask_again: Rc::default(),
            });
        let auto = auto.map(|choose| choose(&request.dialog));
        let focused = window.focused(cx);
        layer.update(cx, |layer, cx| {
            layer.push(request, ticket.clone(), focused, cx)
        });
        if let Some((button, delay)) = auto {
            auto_answer(layer, ticket.clone(), button, delay, window, cx);
        }
    }
    handle.with_view(ticket, window, cx)
}

/// Presses `button` of the ticket's dialog once it is shown and has been on screen for `delay`.
fn auto_answer(
    layer: Entity<DialogLayer>,
    ticket: Entity<Ticket>,
    button: usize,
    delay: Duration,
    window: &mut Window,
    cx: &mut App,
) {
    window
        .spawn(cx, async move |cx| {
            loop {
                let shown = layer
                    .update(cx, |layer, cx| {
                        let shown = layer
                            .queue
                            .front()
                            .is_some_and(|queued| queued.ticket == ticket);
                        if shown && layer.selected != Some(button) {
                            layer.selected = Some(button);
                            cx.notify();
                        }
                        shown
                    })
                    .unwrap_or(true);
                if shown {
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
            }
            cx.background_executor().timer(delay).await;
            cx.update(|window, cx| layer.update(cx, |layer, cx| layer.answer(button, window, cx)))
                .ok();
        })
        .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save() -> Dialog {
        Dialog::warning("Save changes?")
            .primary("Save")
            .danger("Don't Save")
            .cancel("Cancel")
    }

    #[test]
    fn the_main_button_is_on_the_right_and_its_alternative_on_the_left() {
        assert_eq!(save().display_order(), (vec![1], vec![2, 0]));
        assert_eq!(save().default_button(), Some(0));
        assert_eq!(save().cancel_button(), Some(2));
        assert_eq!(save().danger_button(), Some(1));
    }

    #[test]
    fn a_destructive_question_focuses_cancel() {
        let delete = Dialog::warning("Delete?").danger("Delete").cancel("Cancel");
        assert_eq!(delete.display_order(), (vec![], vec![1, 0]));
        assert_eq!(delete.default_button(), Some(1));
        // ⌘D is only for an alternative to a main button.
        assert_eq!(delete.danger_button(), None);
    }

    #[test]
    fn plain_prompts_get_roles() {
        let dialog = Dialog::from_prompt(
            PromptLevel::Warning,
            "Q",
            Some("d"),
            &[
                PromptButton::new("A"),
                PromptButton::new("B"),
                PromptButton::cancel("C"),
            ],
        );
        let roles: Vec<_> = dialog.buttons.iter().map(|b| b.role).collect();
        assert_eq!(
            roles,
            [ButtonRole::Primary, ButtonRole::Normal, ButtonRole::Cancel]
        );
        assert_eq!(dialog.message.as_ref().map(|m| m.as_ref()), Some("d"));
    }
}
