use gpui::prelude::*;
use gpui::{Context, Entity, Subscription};

use crate::base::input::{InputEvent, TextInput};
use crate::frame::ui::membership::{MembershipCard, MembershipFields};

impl MembershipFields {
    /// New fields with what was typed before.
    pub(in crate::frame::ui::membership) fn new(
        email: &str,
        access_code: &str,
        cx: &mut Context<MembershipCard>,
    ) -> Self {
        let email = field(TextInput::in_dialog, "name@example.com", email, cx);
        let in_code = |input: TextInput| input.code().in_dialog();
        let access_code = field(in_code, "FLUX-XXXX-XX", access_code, cx);
        let code = field(in_code, "000000", "", cx);
        Self {
            _subscriptions: [&email, &access_code, &code].map(|input| typed(input, cx)),
            email,
            access_code,
            code,
        }
    }

    /// Nothing can be typed while the server answers.
    pub(in crate::frame::ui::membership) fn lock(
        &self,
        locked: bool,
        cx: &mut Context<MembershipCard>,
    ) {
        for input in [&self.email, &self.access_code, &self.code] {
            input.update(cx, |input, cx| input.set_locked(locked, cx));
        }
    }
}

fn field(
    look: impl FnOnce(TextInput) -> TextInput,
    placeholder: &'static str,
    text: &str,
    cx: &mut Context<MembershipCard>,
) -> Entity<TextInput> {
    cx.new(|cx| {
        let mut input = look(TextInput::new(placeholder, cx));
        input.begin_with(text, cx);
        input
    })
}

/// The person types from now on: what was put into the field before is no correction of theirs, and
/// what the server said stays in sight.
fn typed(input: &Entity<TextInput>, cx: &mut Context<MembershipCard>) -> Subscription {
    cx.subscribe(input, |this, _, _: &InputEvent, cx| {
        this.flow.update(cx, |flow, cx| flow.edited(cx));
        cx.notify();
    })
}
