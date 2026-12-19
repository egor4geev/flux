use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, Render, Window, div, px};

use crate::agents::model::status::{Line, glance, lines};
use crate::agents::ui::status::StatusTooltip;
use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::icons::{IconName, icon};
use crate::base::motion::Appear;
use crate::base::theme::{self, Theme};
use crate::i18n::{tr, trf};

impl Render for StatusTooltip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let session = self.session.read(cx);
        let title = session.title();
        let glance = glance(session.model());
        let lines = lines(&glance, self.finished);
        let long = title.chars().count() > WRAP_CHARS
            || lines.iter().any(|line| match line {
                Line::Waiting(text) | Line::State(text) => text.chars().count() > WRAP_CHARS,
                _ => false,
            });
        let row = |name: IconName, color, text: String, time: Option<String>| {
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .child(icon(name, color).size(px(13.)))
                .child(div().child(text))
                .children(time.map(|time| div().text_color(ui.dim).child(time)))
        };
        let rows: Vec<AnyElement> = lines
            .into_iter()
            .map(|line| match line {
                Line::Command { label, time } => div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(row(
                        IconName::Terminal,
                        ui.accent_text,
                        trf("Running {0}…", &[&"Bash"]),
                        time,
                    ))
                    .child(
                        div()
                            .pl(px(19.))
                            .font_family(theme::code_font())
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.text_muted)
                            .child(label),
                    )
                    .into_any_element(),
                Line::Agents { text, time } => {
                    row(IconName::Agent, ui.accent_text, text, time).into_any_element()
                }
                Line::Background(text) => {
                    row(IconName::Clock, ui.text_muted, text, None).into_any_element()
                }
                Line::Working { time } => row(
                    IconName::Claude,
                    ui.accent_text,
                    tr("Working…").to_string(),
                    time,
                )
                .into_any_element(),
                Line::Waiting(text) => div()
                    .flex()
                    .items_start()
                    .gap_1p5()
                    .child(
                        div()
                            .flex_none()
                            .pt(px(2.))
                            .child(icon(IconName::Question, ui.warning).size(px(13.))),
                    )
                    .child(div().flex_1().min_w_0().line_clamp(3).child(text))
                    .into_any_element(),
                Line::State(text) => div()
                    .text_color(ui.text_muted)
                    .child(text)
                    .into_any_element(),
            })
            .collect();
        let hint = glance.target.filter(|_| self.hint).map(|_| {
            div()
                .pt_0p5()
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.dim)
                .child(tr("Click — to the place in the conversation"))
        });
        // The chrome of `ui::tooltip`, with lines; it pops out of the corner by the pointer as
        // `ui::tooltip` does, once: a tooltip is made anew each time it shows. Right after another
        // one it shows at once and only fades in.
        let appear = if self.handoff {
            Appear::fade()
        } else {
            Appear::pop((0., 0.)).scale(TOOLTIP_SCALE)
        };
        div().pl(px(10.)).pt(px(18.)).child(
            appear.apply(
                "claude-status-tooltip",
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .max_w(px(420.))
                    .when(long, |tooltip| tooltip.w(px(420.)))
                    .px_2()
                    .py_1p5()
                    .rounded(px(RADIUS_SM))
                    .bg(ui.elevated)
                    .border_1()
                    .border_color(ui.elevated_border)
                    .shadow(ui::popover_shadow(ui))
                    .font_family(theme::UI_FONT)
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.foreground)
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_clamp(3)
                            .child(title),
                    )
                    .children(rows)
                    .children(hint),
            ),
        )
    }
}

/// The tooltip grows from this scale, as `ui::tooltip`'s (a tooltip is smaller than a popover).
const TOOLTIP_SCALE: f32 = 0.94;

/// A title or question longer than this wraps: the tooltip takes its full width then — gpui sizes
/// an auto-width box before wrapping, and a wrapped line ran into the status under it.
const WRAP_CHARS: usize = 48;
