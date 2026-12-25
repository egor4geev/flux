//! The line under the search field: what git is doing, what failed, what the repository is left in.

use flux_git::RepoState;
use gpui::prelude::*;
use gpui::{Action, AnyElement, ClickEvent, Context, SharedString, div, px};

use crate::model::conflicts::describe;
use crate::ui::branches::popup::{BranchesPopup, StateLine};
use crate::{self as git, GitStore};
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, Theme, UiColors};

/// The line's height and the space above it: what it takes from the list.
const LINE_HEIGHT: f32 = 34.;

const LINE_MARGIN: f32 = 6.;

/// A failure is told in up to three lines.
const FAILURE_LINES: usize = 3;

const FAILURE_HEIGHT: f32 = 68.;

impl BranchesPopup {
    /// The most urgent state there is: an operation running, a failure, a merge or a rebase that
    /// waits, a detached HEAD.
    fn state(&self, cx: &Context<Self>) -> Option<StateLine> {
        let ui = Theme::ui(cx);
        let git = self.git.read(cx);
        if let Some(activity) = git.activity() {
            return Some(StateLine {
                glyph: None,
                color: ui.accent,
                text: activity.clone(),
                action: None,
            });
        }
        if let Some(failure) = &self.failure {
            return Some(StateLine {
                glyph: Some(IconName::Error),
                color: ui.error,
                text: failure.clone(),
                action: None,
            });
        }
        let in_progress = git.repos_in_progress();
        let waiting = self
            .current_repo
            .filter(|repo| in_progress.contains(repo))
            .or(in_progress.first().copied());
        if let Some(repo) = waiting {
            return Some(StateLine {
                glyph: Some(IconName::Merge),
                color: ui.warning,
                text: named(git, repo, describe(git, repo)),
                action: next_step(git, repo),
            });
        }
        let repo = self.current_repo?;
        let head = &git.repos().get(repo)?.status.branch;
        let detached = head.head.is_none().then(|| head.label()).flatten()?;
        Some(StateLine {
            glyph: Some(IconName::Commit),
            color: ui.info,
            text: named(git, repo, trf("HEAD is detached at {0}", &[&detached])),
            action: Some((tr("New Branch…"), Box::new(git::NewBranch))),
        })
    }

    /// The line, and how much height it takes.
    pub(in crate::ui::branches::popup) fn render_state(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<(AnyElement, f32)> {
        let ui = Theme::ui(cx);
        let state = self.state(cx)?;
        let failure = state.glyph == Some(IconName::Error);
        let height = if failure { FAILURE_HEIGHT } else { LINE_HEIGHT };
        let glyph = match state.glyph {
            Some(glyph) => icon(glyph, state.color).size(px(15.)).into_any_element(),
            None => ui::pulse_dot("branches-activity", 7., state.color),
        };
        let line = div()
            .flex_none()
            .h(px(height))
            .mt(px(LINE_MARGIN))
            .mx(px(LINE_MARGIN))
            .px(px(9.))
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(RADIUS_SM))
            .bg(UiColors::tint(state.color, 0.09))
            .text_size(px(theme::TEXT_SM))
            .child(
                div()
                    .flex_none()
                    .w(px(15.))
                    .flex()
                    .justify_center()
                    .child(glyph),
            )
            .child(
                div()
                    .id("branches-state")
                    .flex_1()
                    .min_w_0()
                    .map(|text| match failure {
                        true => text.line_clamp(FAILURE_LINES),
                        false => text.truncate(),
                    })
                    .tooltip(ui::tooltip(state.text.clone(), None))
                    .child(state.text),
            )
            .children(state.action.map(|(label, action)| {
                div()
                    .id("branches-state-action")
                    .flex_none()
                    .cursor_pointer()
                    .text_color(ui.accent_text)
                    .hover(|style| style.underline())
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.run(action.boxed_clone(), window, cx)
                    }))
                    .child(label)
            }))
            .when(failure, |line| {
                line.child(
                    ui::icon_button("branches-failure-close", IconName::Close, ui)
                        .tooltip(ui::tooltip(tr("Close"), None))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.failure = None;
                            cx.notify();
                        })),
                )
            });
        Some((line.into_any_element(), height + LINE_MARGIN))
    }
}

/// With several repositories, whose state it is.
fn named(git: &GitStore, repo: usize, text: String) -> SharedString {
    if git.repos().len() > 1 {
        format!("{}: {text}", git.repo_name(repo)).into()
    } else {
        text.into()
    }
}

/// What brings an operation to its end.
fn next_step(git: &GitStore, repo: usize) -> Option<(&'static str, Box<dyn Action>)> {
    let conflicts = git
        .conflicts()
        .iter()
        .any(|change| git.repo_index(&change.path) == Some(repo));
    if conflicts {
        return Some((tr("Resolve…"), Box::new(git::ResolveConflicts)));
    }
    match git.operation(repo).state {
        RepoState::Merging => Some((tr("Commit…"), Box::new(git::Commit))),
        RepoState::Rebasing | RepoState::CherryPicking | RepoState::Reverting => Some((
            tr("Continue"),
            Box::new(git::ContinueRepoOperation { repo }),
        )),
        RepoState::Normal | RepoState::Bisecting => None,
    }
}
