//! The row under an answer being typed out: Pause, the speed, Show in Full; Type Again once it is over.

use flux_agent::EntryId;
use gpui::prelude::*;
use gpui::{
    Action, AnyElement, AnyView, App, Context, Div, MouseButton, SharedString, Stateful, Window,
    canvas, div, fill, px,
};

use crate::chat::AgentChat;
use crate::model::transcript::typed_place;
use crate::ui::transcript::{
    ChangeTypingSpeed, PauseTyping, Renderer, ShowWholeAnswer, TypeAnswerAgain, TypedEntry,
};
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::tr;
use flux_base::motion;
use flux_base::selection::place_from_end;
use flux_base::theme;

/// The least height of an answer: its first line, before its first letter.
const LINE: f32 = 20.;

impl Renderer<'_> {
    /// An answer: with a caret at its last letter and the row of the typing under it, while it is
    /// typed or can be typed again.
    pub(in crate::ui::transcript) fn answer(
        &self,
        id: EntryId,
        text: &str,
        streaming: bool,
    ) -> AnyElement {
        let body = self.text(id, text, streaming);
        // As wide as the conversation whatever it says: a table takes the width it is given.
        let answer = div().w_full().min_w_0().flex().flex_col();
        let typed = self.state.typing.entries.get(&id);
        let active = typed.is_some_and(TypedEntry::is_active);
        let caret = typed.filter(|_| active).map(|typed| self.caret(id, typed));
        answer
            .child(
                div()
                    .relative()
                    .w_full()
                    .min_w_0()
                    .when(active, |body| body.min_h(px(LINE)))
                    .child(body)
                    .children(caret),
            )
            .children(typed.and_then(|typed| self.typing_row(id, typed)))
            .into_any_element()
    }

    /// The caret after the last letter typed, painted over the text where the text laid it out.
    fn caret(&self, id: EntryId, typed: &TypedEntry) -> AnyElement {
        let place = typed_place(&typed.shown);
        let (drawn, color) = (self.state.drawn.clone(), self.ui.accent);
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let (origin, line) = match place {
                    Some((text, rest)) => match place_from_end(&drawn, id, text, rest) {
                        Some(place) => place,
                        None => return,
                    },
                    None => (bounds.origin, px(LINE)),
                };
                let height = line.min(px(17.));
                let caret = gpui::Bounds::new(
                    origin + gpui::point(px(1.), (line - height) / 2.),
                    gpui::size(px(2.), height),
                );
                window.paint_quad(fill(caret, color).corner_radii(px(1.)));
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element()
    }

    fn typing_row(&self, id: EntryId, typed: &TypedEntry) -> Option<AnyElement> {
        let row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(4.))
            .mt(px(6.))
            .ml(px(-7.))
            .text_size(px(theme::TEXT_SM))
            .text_color(self.ui.text_muted);
        if !typed.is_active() {
            let again = self.typing_button("again", id, tr("Type Again"), move |chat, cx| {
                chat.type_answer_again(id, cx)
            });
            let tip = keys_tip(tr("Play the answer once more, only here"), TypeAnswerAgain);
            return typed
                .can_type_again()
                .then(|| row.child(again.tooltip(tip)).into_any_element());
        }
        let paused = typed.text.is_paused();
        let (label, tip) = match paused {
            true => (tr("Continue"), tr("Go on from the same letter")),
            false => (tr("Pause"), tr("Hold the text; the agent goes on working")),
        };
        let pause = self
            .typing_button("pause", id, label, move |chat, cx| {
                chat.pause_typing(id, cx)
            })
            .tooltip(keys_tip(tip, PauseTyping));
        let speed = self
            .typing_button("speed", id, self.state.typing.speed.label(), |chat, cx| {
                chat.change_typing_speed(cx)
            })
            .min_w(px(42.))
            .justify_center()
            .tooltip(keys_tip(tr("Change the typing speed"), ChangeTypingSpeed));
        let whole = self
            .typing_button("whole", id, tr("Show in Full"), move |chat, cx| {
                chat.show_whole_answer(id, cx)
            })
            .tooltip(keys_tip(
                tr("Show the whole answer at once"),
                ShowWholeAnswer,
            ));
        // On a pause the text says nothing of how the answer goes.
        let note = paused.then(|| match typed.streaming {
            true => tr("The answer is still coming"),
            false if typed.cut_short => tr("The answer was cut short"),
            false => tr("The answer is complete"),
        });
        Some(
            row.child(pause)
                .child(speed)
                .child(whole)
                .children(note.map(|note| {
                    div()
                        .px(px(7.))
                        .text_color(self.ui.dim)
                        .child(note.to_string())
                }))
                .into_any_element(),
        )
    }

    /// A quiet button of the row. It leaves the keyboard where it is: in the message field.
    fn typing_button(
        &self,
        name: &'static str,
        id: EntryId,
        label: &str,
        run: impl Fn(&mut AgentChat, &mut Context<AgentChat>) + 'static,
    ) -> Stateful<Div> {
        let (ui, chat) = (self.ui, self.chat.clone());
        div()
            .id(SharedString::from(format!("claude-typing-{name}-{id}")))
            .flex_none()
            .h(px(26.))
            .px(px(7.))
            .flex()
            .items_center()
            .whitespace_nowrap()
            .rounded(px(RADIUS_SM))
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
            .active(move |style| motion::press(style.bg(ui.pressed)))
            .child(label.to_string())
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_click(move |_, _, cx| {
                chat.update(cx, |chat, cx| run(chat, cx)).ok();
            })
    }
}

/// A tooltip with the keys of `action`.
fn keys_tip(
    text: &'static str,
    action: impl Action,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |window, cx| ui::tooltip(text, ui::shortcut_for(&action, cx))(window, cx)
}
