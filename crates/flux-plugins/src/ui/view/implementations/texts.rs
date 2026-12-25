//! A view's texts: a plain one, and those of a page (API 0.12) — its title, the headings, the notes,
//! a state.

use flux_plugin::api::ui::{Look, Span, Tone};
use gpui::prelude::*;
use gpui::{AnyElement, Context, div, px};

use crate::base::theme::{self, Theme};
use crate::ui::view::{Chrome, Parent, PluginView, TEXT_SIZE, styled, tone_color};

impl PluginView {
    pub(in crate::ui::view) fn render_text(
        &self,
        index: usize,
        spans: &[Span],
        parent: Parent,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let look = self.look(index);
        let narrow = matches!(self.chrome, Chrome::Island | Chrome::Left);
        let (size, line) = match look {
            Some(Look::Title) => match (self.chrome, parent) {
                (_, Parent::Middle) if self.in_setup(index) => (20., 27.),
                (_, Parent::Middle) => (14., 20.),
                (Chrome::Tab, _) => (22., 29.),
                _ if narrow => (16., 21.5),
                _ => (20., 27.),
            },
            Some(Look::Note) if parent == Parent::Middle => (13., 19.),
            Some(Look::Heading | Look::Note | Look::Status) => (theme::TEXT_SM, 17.),
            _ if parent == Parent::Foot => (theme::TEXT_SM, 17.),
            _ => (TEXT_SIZE, 19.),
        };
        let quiet = matches!(look, Some(Look::Heading | Look::Note)) || parent == Parent::Foot;
        let strong = matches!(look, Some(Look::Title | Look::Heading));
        let spans: Vec<Span> = spans
            .iter()
            .map(|span| Span {
                bold: span.bold || strong,
                tone: match span.tone {
                    Tone::Normal if quiet => Tone::Muted,
                    tone => tone,
                },
                ..span.clone()
            })
            .collect();
        let one_line = parent.is_row();
        let text = div()
            .min_w_0()
            .text_size(px(size))
            .line_height(px(line))
            .when(one_line, |text| text.truncate())
            .when(parent == Parent::Middle, |text| text.text_center())
            .child(styled(&spans, ui, false, one_line));
        let text = match look {
            // A heading keeps away from what is over it, a page's title close to what it says.
            Some(Look::Heading) if !one_line => text.pt(px(if narrow { 10. } else { 17. })),
            Some(Look::Title) if parent == Parent::Block => text.mb(px(-5.)),
            _ => text,
        };
        let before = match look {
            Some(Look::Status) => {
                let tone = spans.first().map_or(Tone::Muted, |span| span.tone);
                Some(
                    div()
                        .flex_none()
                        .size(px(7.))
                        .rounded_full()
                        .bg(tone_color(tone, ui)),
                )
            }
            _ => self.style_icon(index, 14., ui.text_muted, ui),
        };
        match before {
            None => text.into_any_element(),
            Some(mark) => {
                let row = div()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .child(mark);
                match (parent, one_line) {
                    (Parent::Middle, _) => row.justify_center().child(text),
                    (_, true) => row.child(text),
                    // On lines of its own the text takes the room beside the mark.
                    (_, false) => row.w_full().child(text.flex_1()),
                }
                .into_any_element()
            }
        }
    }
}
