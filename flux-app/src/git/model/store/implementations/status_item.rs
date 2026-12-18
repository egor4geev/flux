//! The branch item of the status bar, pulsing while git is at work.

use std::time::Duration;

use flux_git::RepoState;
use gpui::{
    Div, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div,
    px,
};

use crate::base::icons::{IconName, icon};
use crate::base::theme::UiColors;
use crate::git::model::store::{Commit, GitStore, ResolveConflicts};
use crate::i18n::{tr, trf};

/// The operation in progress, in the status bar: a running one ("Pushing… 45%"), otherwise the
/// state a repository is left in ("Merging · 2 conflicts", "Rebasing 2/5") — a click shows the
/// conflicts, or the commit window that concludes the operation.
pub fn status_item(git: &GitStore, ui: UiColors) -> Option<gpui::AnyElement> {
    // Each fades in as it comes (`crate::base::motion`); the activity's icon pulses while git works.
    if let Some(activity) = git.activity() {
        return Some(
            crate::base::motion::Appear::fade().apply(
                "git-activity-appear",
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .child(busy_pulse(
                        div().child(icon(IconName::Branch, ui.violet).size(px(13.))),
                    ))
                    .child(activity.clone()),
            ),
        );
    }
    let conflicts = git.conflicts().len();
    let counted = crate::i18n::trn(conflicts, "{n} conflict", "{n} conflicts");
    let state = git.repos_in_progress().first().and_then(|&repo| {
        let operation = git.operation(repo);
        Some(match operation.state {
            RepoState::Merging => tr("Merging").to_string(),
            RepoState::Rebasing => match operation.step {
                Some((step, total)) => trf("Rebasing {0}/{1}", &[&step, &total]),
                None => tr("Rebasing").to_string(),
            },
            RepoState::CherryPicking => tr("Cherry-picking").to_string(),
            RepoState::Reverting => tr("Reverting").to_string(),
            RepoState::Normal | RepoState::Bisecting => return None,
        })
    });
    // Conflicts without an operation: an unstash that conflicted.
    let text = match (state, conflicts) {
        (Some(state), 0) => state,
        (Some(state), _) => format!("{state} · {counted}"),
        (None, 0) => return None,
        (None, _) => counted,
    };
    let color = if conflicts > 0 {
        ui.vcs_conflict
    } else {
        ui.warning
    };
    Some(
        crate::base::motion::Appear::fade().apply(
            "git-operation-appear",
            div()
                .id("git-operation")
                .flex_none()
                .flex()
                .items_center()
                .gap_1p5()
                .px_1p5()
                .rounded(px(crate::base::components::RADIUS_SM))
                .cursor_pointer()
                .text_color(color)
                .hover(move |style| style.bg(ui.hover))
                .on_click(move |_, window, cx| {
                    if conflicts > 0 {
                        window.dispatch_action(Box::new(ResolveConflicts), cx)
                    } else {
                        window.dispatch_action(Box::new(Commit), cx)
                    }
                })
                .child(icon(IconName::Merge, color).size(px(13.)))
                .child(text),
        ),
    )
}

/// How long one pulse of the activity's icon takes.
const BUSY_PULSE: Duration = Duration::from_millis(1100);

/// `element` pulsing while it is drawn — git at work (a repeating animation ticks at 30 fps; still
/// when motion is off).
fn busy_pulse(element: Div) -> gpui::AnyElement {
    use gpui::AnimationExt as _;
    if !crate::base::motion::enabled() {
        return element.into_any_element();
    }
    element
        .with_animation(
            "git-activity-pulse",
            gpui::Animation::new(BUSY_PULSE).repeat(),
            |element, delta| element.opacity(0.35 + 0.65 * (1. - (2. * delta - 1.).abs())),
        )
        .into_any_element()
}
