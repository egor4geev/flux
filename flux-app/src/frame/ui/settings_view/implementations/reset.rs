//! Back to the defaults: a section, all of them. The projects, the accounts and the history are not
//! parameters, so nothing here reaches them.

use gpui::{Context, Window};

use crate::base::dialog::Dialog;
use crate::frame::model::settings_view::Section;
use crate::frame::ui::settings_view::SettingsView;
use crate::i18n::{tr, trf, trn};

impl SettingsView {
    /// Asks, then resets the changed parameters of the page `section`, or of all of them.
    pub(super) fn ask_reset(
        &mut self,
        section: Option<Section>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let changed = self.changed(section.as_ref(), cx);
        let count: usize = changed.iter().map(|(_, params)| params.len()).sum();
        let title = match (&section, changed.first()) {
            (_, None) => return,
            (Some(_), Some((page, _))) => trf("Reset the “{0}” section?", &[&page.title]),
            (None, Some(_)) => tr("Reset all settings?").to_string(),
        };
        let dialog = Dialog::warning(title)
            .message(trn(
                count,
                "{n} parameter goes back to its default. Your projects, chats, accounts and plugins stay.",
                "{n} parameters go back to their defaults. Your projects, chats, accounts and plugins stay.",
            ))
            .danger(tr("Reset"))
            .cancel(tr("Cancel"));
        let answer = dialog.show(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if answer.await != Some(0) {
                return;
            }
            this.update_in(cx, |this, window, cx| {
                // As they are now: they may have changed while the question was open.
                let params: Vec<_> = this
                    .changed(section.as_ref(), cx)
                    .into_iter()
                    .flat_map(|(_, params)| params)
                    .collect();
                // After this update: a parameter may change what the window itself is drawn from.
                window.defer(cx, move |window, cx| {
                    for param in params {
                        param.reset(window, cx);
                    }
                    window.refresh();
                });
            })
            .ok();
        })
        .detach();
    }
}
