//! The question before running commands are terminated.

use gpui::{App, Task, Window};

use crate::model::closing::question;
use flux_base::dialog::Dialog;
use flux_base::i18n::tr;
use flux_base::icons::IconName;

/// Asks whether to terminate the `commands` that run in what is being closed: Terminate or Cancel, with "Don't ask
/// again" (Settings: `terminal.confirm_terminate`). `true` — terminate; with nothing running, at once.
pub(crate) fn confirm_terminate(
    commands: &[String],
    window: &mut Window,
    cx: &mut App,
) -> Task<bool> {
    if commands.is_empty() || !flux_base::settings::confirm_terminate(cx) {
        return Task::ready(true);
    }
    let (title, message) = question(commands);
    let answer = flux_base::dialog::ask(
        Dialog::info(title)
            .icon(IconName::Terminal)
            .message(message)
            .primary(tr("Terminate"))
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
