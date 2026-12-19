//! A card's parts: the progress bar and the icon of its kind.

use std::time::Duration;

use gpui::prelude::*;
use gpui::{Animation, AnimationExt, Div, ElementId, Hsla, IntoElement, div, px, relative};

use crate::base::icons::IconName;
use crate::base::motion::{self, TransitionExt};
use crate::base::theme::UiColors;
use crate::base::ui::notifications::{NotificationKind, Progress};

/// Height of the progress bar of a task in progress.
const PROGRESS_HEIGHT: f32 = 4.;

/// An unknown amount of work: a segment of this share of the bar sweeps across it, again and again.
const SWEEP_WIDTH: f32 = 0.35;

const SWEEP: motion::Curve =
    motion::Curve::eased(Duration::from_millis(1300), motion::Easing::InOutCubic);

/// A thin bar: the done part in the accent color; an unknown amount is a segment sweeping across
/// the bar, again and again while it is drawn (with animations off, the whole bar, dimmer).
pub fn progress_bar(progress: Progress, ui: UiColors) -> impl IntoElement + use<> {
    bar(progress, None, ui)
}

/// [`progress_bar`]; with `glide`, the done part glides to each new fraction ([`motion::SMOOTH`]),
/// `glide` keeping the fraction between frames (unique among the bar's siblings).
pub(in crate::base::ui::notifications) fn bar(
    progress: Progress,
    glide: Option<ElementId>,
    ui: UiColors,
) -> Div {
    let track = div()
        .mt_1()
        .w_full()
        .h(px(PROGRESS_HEIGHT))
        .rounded(px(PROGRESS_HEIGHT / 2.))
        .overflow_hidden()
        .bg(ui.input_border);
    let part = || div().h_full().rounded(px(PROGRESS_HEIGHT / 2.));
    match progress {
        // A repeating animation: it ticks on the shared 30 fps grid, and only while the bar is
        // drawn — while the work goes on.
        Progress::Indeterminate if motion::enabled() => track.relative().child(
            part()
                .absolute()
                .top_0()
                .w(relative(SWEEP_WIDTH))
                .bg(ui.accent)
                .with_animation(
                    "progress-sweep",
                    Animation::new(SWEEP.duration()).repeat(),
                    |segment, t| {
                        segment.left(relative(motion::lerp(-SWEEP_WIDTH, 1., SWEEP.ease(t))))
                    },
                ),
        ),
        Progress::Indeterminate => track.child(part().w_full().bg(UiColors::tint(ui.accent, 0.45))),
        Progress::Fraction(done) => {
            // Not a number (a plugin's 0 / 0) is nothing done: a target that never equals itself
            // would glide forever.
            let done = if done.is_nan() {
                0.
            } else {
                done.clamp(0., 1.)
            };
            let fill = part().bg(ui.accent);
            match glide {
                Some(id) => track.child(fill.with_transition(
                    id,
                    done,
                    motion::SMOOTH,
                    |fill, done| fill.w(relative(done)),
                )),
                None => track.child(fill.w(relative(done))),
            }
        }
    }
}

pub fn kind_icon(kind: NotificationKind, ui: UiColors) -> (IconName, Hsla) {
    match kind {
        NotificationKind::Info => (IconName::Info, ui.info),
        NotificationKind::Success => (IconName::CheckCircle, ui.success),
        NotificationKind::Warning => (IconName::Warning, ui.warning),
        NotificationKind::Error => (IconName::Error, ui.error),
    }
}
