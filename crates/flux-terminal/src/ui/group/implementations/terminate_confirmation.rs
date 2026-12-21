//! The question before a running command is terminated.

use gpui::{App, Task, Window};

use flux_base::dialog::Dialog;
use flux_base::i18n::tr;

/// Asks whether to terminate what runs in a terminal being closed (`dialog` — the question): Terminate
/// or Cancel, with "Don't ask again" (Settings: `terminal.confirm_terminate`). `true` — terminate.
pub(crate) fn confirm_terminate(dialog: Dialog, window: &mut Window, cx: &mut App) -> Task<bool> {
    if !flux_base::settings::confirm_terminate(cx) {
        return Task::ready(true);
    }
    let answer = flux_base::dialog::ask(
        dialog
            .danger(tr("Terminate"))
            .cancel(tr("Cancel"))
            .dont_ask_again(),
        window,
        cx,
    );
    cx.spawn(async move |cx| {
        let Some(answer) = answer.await.filter(|answer| answer.button == 0) else {
            return false;
        };
        if answer.dont_ask_again {
            cx.update(|cx| flux_base::settings::set_confirm_terminate(false, cx))
                .ok();
        }
        true
    })
}
