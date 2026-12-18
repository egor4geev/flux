use flux_plugin::api::ui::{Delivery, Message, RichSpan};
use gpui::prelude::*;
use gpui::{AnyElement, div, px};

use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, UiColors};
use crate::i18n::{tr, trf};
use crate::plugins::ui::conversation::view::{civil_date, local_seconds};

pub(in crate::plugins::ui::conversation::view) fn render_notice(
    spans: &[RichSpan],
    ui: UiColors,
) -> AnyElement {
    let text: String = spans.iter().map(|span| span.text.as_str()).collect();
    div()
        .w_full()
        .flex()
        .justify_center()
        .child(
            div()
                .px(px(10.))
                .py(px(2.))
                .rounded(px(10.))
                .bg(UiColors::tint(ui.foreground, 0.05))
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(text),
        )
        .into_any_element()
}

/// The time, "edited" and the delivery mark at a bubble's foot (under a sticker, on a pill).
pub(in crate::plugins::ui::conversation::view) fn render_meta(
    message: &Message,
    under_sticker: bool,
    ui: UiColors,
) -> AnyElement {
    let minutes = local_seconds(message.date).rem_euclid(86_400) / 60;
    let clock = format!("{:02}:{:02}", minutes / 60, minutes % 60);
    let mark = message.delivery.map(|delivery| match delivery {
        Delivery::Sending => icon(IconName::Clock, ui.dim),
        Delivery::Sent => icon(IconName::Check, ui.dim),
        Delivery::Read => icon(IconName::CheckAll, ui.accent_text),
        Delivery::Failed => icon(IconName::Error, ui.error),
    });
    let meta = div()
        .flex()
        .items_center()
        .gap(px(4.))
        .text_size(px(10.5))
        .text_color(ui.dim)
        .when(under_sticker, |meta| {
            meta.px(px(6.))
                .py(px(1.))
                .rounded(px(8.))
                .bg(UiColors::tint(ui.shadow, 0.35))
                .text_color(ui.text_muted)
        });
    // A channel's post signed by its author (part 5): the name, dim, before the views.
    let signature = message
        .views
        .and(message.author.as_ref())
        .filter(|author| author.avatar.is_none())
        .map(|author| author.name.clone());
    // An advertisement (part 5): its label in place of the time and the marks.
    let meta = match &message.sponsored {
        Some(label) => meta.child(label.clone()),
        None => meta
            .children(signature.map(|name| div().max_w(px(180.)).mr(px(4.)).truncate().child(name)))
            // A channel's post (part 5): the eye and how many have seen it.
            .when_some(message.views, |meta, views| {
                meta.child(icon(IconName::Eye, ui.dim).size(px(12.)))
                    .child(div().mr(px(4.)).child(short_count(views)))
            })
            .when(message.edited, |meta| meta.child(tr("edited")))
            .child(clock)
            .children(mark.map(|mark| mark.size(px(12.)))),
    };
    // At the bubble's right; under an incoming sticker, at its left.
    div()
        .flex()
        .map(|row| {
            if under_sticker && !message.outgoing {
                row.justify_start()
            } else {
                row.justify_end()
            }
        })
        .child(meta)
        .into_any_element()
}

/// A post's views as Telegram's apps write them: "950", "1.2K", "12K", "1.5M".
pub(in crate::plugins::ui::conversation::view) fn short_count(count: u32) -> String {
    let short = |value: f64, unit: &str| {
        let text = if value < 10. {
            format!("{:.1}", (value * 10.).floor() / 10.)
        } else {
            format!("{}", value.floor())
        };
        format!("{}{unit}", text.trim_end_matches(".0"))
    };
    match count {
        0..1_000 => count.to_string(),
        1_000..1_000_000 => short(f64::from(count) / 1e3, "K"),
        _ => short(f64::from(count) / 1e6, "M"),
    }
}

/// A day's line between days: "Today", "Yesterday", "17 November", with the year when not this
/// one.
pub(in crate::plugins::ui::conversation::view) fn day_divider(
    local: i64,
    now: i64,
    ui: UiColors,
) -> AnyElement {
    let (day, today) = (local.div_euclid(86_400), now.div_euclid(86_400));
    let label = if day == today {
        tr("Today").to_string()
    } else if day + 1 == today {
        tr("Yesterday").to_string()
    } else {
        let (year, month, date) = civil_date(day);
        let (this_year, _, _) = civil_date(today);
        let month = month_day(month, date);
        if year == this_year {
            month
        } else {
            format!("{month} {year}")
        }
    };
    div()
        .w_full()
        .flex()
        .justify_center()
        .pb(px(6.))
        .child(
            div()
                .px(px(10.))
                .py(px(2.))
                .rounded(px(10.))
                .bg(UiColors::tint(ui.foreground, 0.047))
                .text_size(px(11.5))
                .text_color(ui.text_muted)
                .child(label),
        )
        .into_any_element()
}

/// The "New messages" line.
pub(in crate::plugins::ui::conversation::view) fn unread_divider(
    column: f32,
    ui: UiColors,
) -> AnyElement {
    let line = || div().flex_1().h(px(1.)).bg(UiColors::tint(ui.accent, 0.33));
    div()
        .w(px(column))
        .flex()
        .items_center()
        .gap(px(10.))
        .py(px(4.))
        .text_size(px(11.5))
        .text_color(ui.accent_text)
        .child(line())
        .child(tr("New messages"))
        .child(line())
        .into_any_element()
}

pub(in crate::plugins::ui::conversation::view) fn loading_pill(ui: UiColors) -> gpui::Div {
    div().left_0().right_0().flex().justify_center().child(
        div()
            .px(px(10.))
            .py(px(2.))
            .rounded(px(10.))
            .bg(ui.elevated)
            .border_1()
            .border_color(ui.elevated_border)
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_muted)
            .child(tr("Loading…")),
    )
}

/// "17 November".
fn month_day(month: u32, day: u32) -> String {
    let template = match month {
        1 => "January {0}",
        2 => "February {0}",
        3 => "March {0}",
        4 => "April {0}",
        5 => "May {0}",
        6 => "June {0}",
        7 => "July {0}",
        8 => "August {0}",
        9 => "September {0}",
        10 => "October {0}",
        11 => "November {0}",
        _ => "December {0}",
    };
    trf(template, &[&day])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_read_as_short_counts() {
        assert_eq!(short_count(0), "0");
        assert_eq!(short_count(950), "950");
        assert_eq!(short_count(1_000), "1K");
        assert_eq!(short_count(1_249), "1.2K");
        assert_eq!(short_count(12_345), "12K");
        assert_eq!(short_count(999_999), "999K");
        assert_eq!(short_count(1_500_000), "1.5M");
    }
}
