use flux_base::membership::{Membership, MembershipError};
use gpui::{Context, Focusable as _, Subscription, Window};

use crate::base::dialog::Dialog;
use crate::base::icons::IconName;
use crate::frame::model::membership::{MembershipFlow, Operation, Screen};
use crate::frame::ui::membership::{MembershipCard, MembershipFields};
use crate::i18n::tr;

impl MembershipCard {
    pub(in crate::frame) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let flow = MembershipFlow::global(cx);
        let subscriptions: Vec<Subscription> = vec![
            cx.observe_in(&flow, window, |this, _, window, cx| this.follow(window, cx)),
            cx.observe_global_in::<Membership>(window, |this, window, cx| this.follow(window, cx)),
        ];
        let state = flow.read(cx);
        let (screen, busy, unknown) = (state.screen(cx), state.busy(), is_unknown(state));
        let (email, access_code) = state.typed(cx);
        let fields = MembershipFields::new(&email, &access_code, cx);
        fields.lock(busy.is_some(), cx);
        Self {
            flow,
            fields,
            with_access_code: !access_code.is_empty() || unknown,
            screen,
            busy,
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        }
    }

    /// The fields of another screen, as the flow has them.
    fn renew_fields(&mut self, cx: &mut Context<Self>) {
        let (email, access_code) = self.flow.read(cx).typed(cx);
        self.with_access_code = !access_code.is_empty();
        self.fields = MembershipFields::new(&email, &access_code, cx);
    }

    /// The flow or the status changed, here or in another window.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let flow = self.flow.read(cx);
        let (screen, busy, failed) = (flow.screen(cx), flow.busy(), flow.failed());
        let unknown = is_unknown(flow);
        let finished = busy.is_none() && self.busy.is_some();
        self.busy = busy;
        if screen != self.screen {
            self.screen = screen;
            // Whoever is busy elsewhere in Settings keeps the keyboard.
            let focused = self.focus_handle.contains_focused(window, cx);
            self.renew_fields(cx);
            if focused {
                self.focus_screen(window, cx);
            }
        }
        self.fields.lock(busy.is_some(), cx);
        self.with_access_code |= unknown;
        // The next digits take the place of the wrong ones.
        if finished && matches!(failed, Some((Operation::Confirm, _))) {
            self.fields
                .code
                .update(cx, |input, cx| input.select_all(cx));
        }
        cx.notify();
    }

    /// The keyboard goes where the screen begins.
    fn focus_screen(&self, window: &mut Window, cx: &Context<Self>) {
        let handle = match self.screen {
            Screen::Address => self.fields.email.focus_handle(cx),
            Screen::Code => self.fields.code.focus_handle(cx),
            Screen::Status => self.focus_handle.clone(),
        };
        window.focus(&handle);
    }

    /// The main button, or ↵ in a field.
    pub(in crate::frame::ui::membership) fn submit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.screen {
            Screen::Address => {
                let email = self.fields.email.read(cx).text();
                if email.trim().is_empty() {
                    return;
                }
                let access_code = Some(self.fields.access_code.read(cx).text().trim().to_string())
                    .filter(|code| self.with_access_code && !code.is_empty());
                self.flow
                    .update(cx, |flow, cx| flow.request(email, access_code, cx));
            }
            Screen::Code => {
                let code = self.fields.code.read(cx).text();
                if code.trim().is_empty() {
                    return;
                }
                self.flow.update(cx, |flow, cx| flow.confirm(code, cx));
            }
            Screen::Status => return,
        }
        // The button turns into its busy form and can't hold the focus.
        self.focus_submitted(window, cx);
    }

    fn focus_submitted(&self, window: &mut Window, cx: &Context<Self>) {
        // ↵ in the access code leaves the keyboard there.
        if !self.fields.access_code.focus_handle(cx).is_focused(window) {
            self.focus_screen(window, cx);
        }
    }

    pub(in crate::frame::ui::membership) fn send_again(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.flow.update(cx, |flow, cx| flow.request_again(cx));
        self.focus_screen(window, cx);
    }

    pub(in crate::frame::ui::membership) fn toggle_access_code(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.with_access_code = !self.with_access_code;
        let handle = match self.with_access_code {
            true => self.fields.access_code.focus_handle(cx),
            false => self.fields.email.focus_handle(cx),
        };
        window.focus(&handle);
        self.flow.update(cx, |flow, cx| flow.edited(cx));
        cx.notify();
    }

    pub(in crate::frame::ui::membership) fn ask_to_unlink(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let answer = Dialog::info(tr("Unlink the status?"))
            .icon(IconName::Shield)
            .message(tr(
                "It will leave this computer. The same email brings it back.",
            ))
            .primary(tr("Unlink"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if answer.await != Some(0) {
                return;
            }
            this.update_in(cx, |this, window, cx| {
                window.focus(&this.focus_handle);
                this.flow.update(cx, |flow, cx| flow.unlink(cx));
            })
            .ok();
        })
        .detach();
    }
}

/// The server doesn't know the address: a friend's access code is one of the ways out.
fn is_unknown(flow: &MembershipFlow) -> bool {
    matches!(flow.failed(), Some((_, MembershipError::UnknownAddress)))
}
