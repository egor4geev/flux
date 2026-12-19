use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{Animation, AnimationExt as _, AnyElement, App, FontWeight, Hsla, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::region_guard::{self, Verdict};
use crate::base::theme::{self, UiColors};
use crate::i18n::{tr, trf};

/// One breath of the pulse while Flux asks.
const PULSE: Duration = Duration::from_millis(1100);

// --- Words and marks ---

/// How long ago: "just now", "12 s ago", "3 min ago", "2 h ago".
pub(crate) fn ago(at: Instant) -> String {
    let seconds = at.elapsed().as_secs();
    match seconds {
        0..5 => tr("just now").to_string(),
        5..60 => trf("{0} s ago", &[&seconds]),
        60..3600 => trf("{0} min ago", &[&(seconds / 60)]),
        _ => trf("{0} h ago", &[&(seconds / 3600)]),
    }
}

/// "Checked 12 s ago" — `None` before the first answer.
pub(crate) fn checked(verdict: &Verdict) -> Option<String> {
    verdict
        .checked_at()
        .map(|at| trf("Checked {0}", &[&ago(at)]))
}

/// What the verdict means for the agent named `agent` ("Gemini"), in a few words.
pub(crate) fn state(verdict: &Verdict, agent: &str) -> String {
    match verdict {
        Verdict::Off => tr("The country check is off").to_string(),
        Verdict::Checking => tr("Checking the country…").to_string(),
        Verdict::Allowed(_) => trf("{0}'s requests are allowed", &[&agent]),
        Verdict::Blocked(_) | Verdict::Unknown(_) => trf("{0} is blocked", &[&agent]),
    }
}

/// "Finland (FI) · 203.0.113.7".
pub(crate) fn place(verdict: &Verdict) -> Option<String> {
    let location = verdict.location()?;
    let label = region_guard::country_label(&location.country);
    Some(match &location.ip {
        Some(ip) => format!("{label} · {ip}"),
        None => label,
    })
}

/// The tooltip of a flag: where and when it was checked.
pub(crate) fn tooltip_text(verdict: &Verdict) -> String {
    let first = match verdict {
        Verdict::Off => tr("The country check is off").to_string(),
        Verdict::Unknown(_) => tr("The country of the IP address is unknown").to_string(),
        Verdict::Checking => tr("Checking the country of the IP address…").to_string(),
        _ => place(verdict).unwrap_or_default(),
    };
    [Some(first), checked(verdict)]
        .into_iter()
        .flatten()
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The color of the verdict's words: red while Claude is blocked.
pub(crate) fn tone(verdict: &Verdict, ui: UiColors) -> Hsla {
    match verdict {
        Verdict::Blocked(_) | Verdict::Unknown(_) => ui.error,
        Verdict::Allowed(_) => ui.success,
        Verdict::Off | Verdict::Checking => ui.dim,
    }
}

/// The verdict's mark, `size` points: the country's flag, a warning sign when it couldn't be told,
/// a pulsing globe while Flux asks (`id` — the pulse's). `None` — the check is off.
pub(crate) fn mark(
    verdict: &Verdict,
    size: f32,
    id: &'static str,
    ui: UiColors,
) -> Option<AnyElement> {
    match verdict {
        Verdict::Off => None,
        Verdict::Checking => Some(pulse(id, icon(IconName::Globe, ui.dim).size(px(size)))),
        Verdict::Allowed(check) | Verdict::Blocked(check) => {
            Some(flag(&check.location.country, size))
        }
        Verdict::Unknown(_) => Some(
            icon(IconName::Warning, ui.error)
                .size(px(size))
                .into_any_element(),
        ),
    }
}

/// A country's flag as an emoji of `size` points.
pub(crate) fn flag(code: &str, size: f32) -> AnyElement {
    div()
        .flex_none()
        .text_size(px(size))
        .line_height(px(size + 2.))
        .child(region_guard::flag(code))
        .into_any_element()
}

/// Compact pill chip for the Agents console header: "🇫🇮 FI" (green tint when allowed, red when
/// blocked, neutral while checking). Returns `None` when the country check is turned off.
pub(crate) fn flag_chip(verdict: &Verdict, ui: UiColors) -> Option<AnyElement> {
    if *verdict == Verdict::Off {
        return None;
    }
    let code = match verdict {
        Verdict::Allowed(check) | Verdict::Blocked(check) => check.location.country.clone(),
        Verdict::Unknown(_) => "?".to_string(),
        Verdict::Off | Verdict::Checking => "…".to_string(),
    };
    let (bg, border, fg) = match verdict {
        Verdict::Allowed(_) => (
            UiColors::tint(ui.success, 0.14),
            UiColors::tint(ui.success, 0.28),
            ui.success,
        ),
        Verdict::Blocked(_) | Verdict::Unknown(_) => (
            UiColors::tint(ui.error, 0.16),
            UiColors::tint(ui.error, 0.34),
            ui.error,
        ),
        Verdict::Off | Verdict::Checking => (
            UiColors::tint(ui.foreground, 0.06),
            ui.island_border,
            ui.text_muted,
        ),
    };
    Some(
        div()
            .h(px(22.))
            .px(px(7.))
            .rounded(px(ui::RADIUS_SM))
            .bg(bg)
            .border_1()
            .border_color(border)
            .flex()
            .items_center()
            .gap_1()
            .text_size(px(theme::TEXT_XS))
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg)
            .hover(move |s| s.opacity(0.9))
            .children(mark(verdict, 12., "claude-console-region-pulse", ui))
            .child(code)
            .into_any_element(),
    )
}

/// Representative verdict for the status bar pill and its hover tooltip: first blocked agent,
/// otherwise first active agent, falling back to the default agent.
pub(in crate::agents::ui::region_status) fn status_bar_verdict(cx: &App) -> Verdict {
    let verdicts: Vec<Verdict> = crate::base::agent_registry::enabled_factories(cx)
        .into_iter()
        .map(|f| region_guard::verdict_for(f.descriptor().id.as_str(), cx))
        .collect();
    verdicts
        .iter()
        .find(|v| v.blocks())
        .or_else(|| verdicts.iter().find(|v| **v != Verdict::Off))
        .cloned()
        .unwrap_or_else(|| region_guard::verdict(cx))
}

/// A slow pulse of `element` while it is drawn (still when motion is off).
pub(crate) fn pulse<E: IntoElement + Styled + 'static>(id: &'static str, element: E) -> AnyElement {
    if !crate::base::motion::enabled() {
        return element.into_any_element();
    }
    element
        .with_animation(id, Animation::new(PULSE).repeat(), |element, delta| {
            element.opacity(0.35 + 0.65 * (1. - (2. * delta - 1.).abs()))
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_agent::region::Location;
    use region_guard::{Check, Failure};

    fn check(country: &str, ip: Option<&str>) -> Check {
        Check {
            location: Location {
                country: country.into(),
                ip: ip.map(str::to_string),
            },
            at: Instant::now(),
        }
    }

    #[test]
    fn the_tooltip_says_where_and_when() {
        // The country as the system names it ("Finland (FI)" on a Mac: `countries_have_names`).
        let country = region_guard::country_label;
        let allowed = Verdict::Allowed(check("FI", Some("203.0.113.7")));
        assert_eq!(
            tooltip_text(&allowed),
            format!("{} · 203.0.113.7\nChecked just now", country("FI"))
        );
        let blocked = Verdict::Blocked(check("RU", None));
        assert_eq!(
            tooltip_text(&blocked),
            format!("{}\nChecked just now", country("RU"))
        );
        let unknown = Verdict::Unknown(Failure {
            error: "offline".into(),
            at: Instant::now(),
        });
        assert_eq!(
            tooltip_text(&unknown),
            "The country of the IP address is unknown\nChecked just now"
        );
        assert_eq!(
            tooltip_text(&Verdict::Checking),
            "Checking the country of the IP address…"
        );
    }

    #[test]
    fn times_read_as_ago() {
        let now = Instant::now();
        assert_eq!(ago(now), "just now");
        if let Some(earlier) = now.checked_sub(Duration::from_secs(42)) {
            assert_eq!(ago(earlier), "42 s ago");
        }
        if let Some(earlier) = now.checked_sub(Duration::from_secs(185)) {
            assert_eq!(ago(earlier), "3 min ago");
        }
    }
}
