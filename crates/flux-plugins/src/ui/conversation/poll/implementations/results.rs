use flux_plugin::api::ui::{PollOption, RichSpan};
use gpui::prelude::*;
use gpui::{AnyElement, FontWeight, StyledText, div, px, relative};

use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, UiColors};
use crate::ui::conversation::poll::{Verdict, verdict};
use crate::ui::conversation::view::{LINE_HEIGHT, TEXT_SIZE, rich_runs};

/// The share on an answered option's left: "100%".
const SHARE: f32 = 36.;

/// The bar under an answered option's text.
const BAR: f32 = 4.;

/// An option of an answered poll: its share, the text and its mark, the bar under the text.
pub(in crate::ui::conversation::poll) fn render_result(
    index: usize,
    option: &PollOption,
    quiz: bool,
    ui: UiColors,
) -> AnyElement {
    let verdict = verdict(option, quiz);
    let mark = match verdict {
        Verdict::Plain => None,
        Verdict::Chosen | Verdict::Right => Some(icon(IconName::Check, verdict.color(ui))),
        Verdict::Wrong => Some(icon(IconName::Close, verdict.color(ui))),
    };
    div()
        .id(("fg-poll-result", index))
        .flex()
        .gap(px(9.))
        .child(
            div()
                .flex_none()
                .w(px(SHARE))
                .text_size(px(theme::TEXT_SM))
                .line_height(px(LINE_HEIGHT))
                .font_weight(FontWeight::SEMIBOLD)
                .child(format!("{}%", option.percent.min(100))),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .min_w_0()
                                .text_size(px(TEXT_SIZE))
                                .line_height(px(LINE_HEIGHT))
                                .child(styled(&option.text, false, ui)),
                        )
                        .children(mark.map(|mark| mark.size(px(14.)).flex_none())),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(BAR))
                        .rounded(px(BAR / 2.))
                        .bg(UiColors::tint(ui.foreground, 0.08))
                        .child(
                            div()
                                .h_full()
                                .min_w(px(BAR))
                                .w(relative(f32::from(option.percent.min(100)) / 100.))
                                .rounded(px(BAR / 2.))
                                .bg(verdict.color(ui)),
                        ),
                ),
        )
        .into_any_element()
}

/// Rich spans as one styled text (bold all through for the question).
pub(in crate::ui::conversation::poll) fn styled(
    spans: &[RichSpan],
    bold: bool,
    ui: UiColors,
) -> StyledText {
    let (text, mut runs, ..) = rich_runs(spans, true, ui);
    if bold {
        for run in &mut runs {
            run.font.weight = FontWeight::BOLD;
        }
    }
    StyledText::new(text).with_runs(runs)
}
