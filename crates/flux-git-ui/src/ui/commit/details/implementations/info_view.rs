//! What a commit says of itself: its message, branches and tags, the author, the hash and the parents, where it is.

use flux_git::CommitDetails;
use gpui::prelude::*;
use gpui::{AnyElement, ClipboardItem, Context, Div, FontWeight, SharedString, div, px};

use crate::model::commit::details::{branches_phrase, committer_line, initials, split_message};
use crate::model::log::view::{format_full_time, labels_at};
use crate::push_dialog::now_seconds;
use crate::ui::commit::details::CommitDetailsView;
use crate::ui::rows::{ChipKind, chip};
use crate::{self as git};
use flux_base::components::{self as ui, RADIUS_XS};
use flux_base::i18n::{tr, trn};
use flux_base::icons::{self, IconName};
use flux_base::theme::{self, Theme, UiColors};
use flux_git::RefKind;

const AVATAR: f32 = 28.;

const SMALL: f32 = 11.5;

impl CommitDetailsView {
    pub(in crate::ui::commit::details) fn render_info(
        &self,
        commits: &[CommitDetails],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        match commits {
            [details] => self.render_commit(details, ui, cx).into_any_element(),
            several => Self::render_several(several, ui).into_any_element(),
        }
    }

    fn render_commit(&self, details: &CommitDetails, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let commit = &details.commit;
        let (subject, body) = split_message(&details.message);
        let date = format_full_time(now_seconds(), commit.author_time);
        let author = div()
            .mt(px(12.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(avatar(&commit.author, ui))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(commit.author.clone()))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(SMALL))
                            .text_color(ui.text_muted)
                            .child(format!("{} · {date}", commit.author_email)),
                    ),
            );
        div()
            .child(self.render_message(subject, body, ui, cx))
            .children(self.render_chips(&commit.oid, ui, cx))
            .child(author)
            .children(committer_line(details, now_seconds()).map(|line| {
                div()
                    .mt(px(6.))
                    .text_size(px(SMALL))
                    .text_color(ui.text_muted)
                    .child(line)
            }))
            .child(self.render_facts(details, ui, cx))
            .child(self.render_branches(ui, cx))
    }

    fn render_message(
        &self,
        subject: &str,
        body: &str,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let bold = gpui::Font {
            weight: FontWeight::SEMIBOLD,
            ..gpui::font(theme::ui_font())
        };
        let plain = gpui::font(theme::ui_font());
        // Plugins' links: `TRACK-142` goes to its task.
        let subject = flux_base::links::linked_plain(
            "details-subject",
            subject.to_string().into(),
            bold,
            ui.foreground,
            cx,
        );
        let body = (!body.is_empty()).then(|| {
            flux_base::links::linked_plain(
                "details-body",
                body.to_string().into(),
                plain,
                ui.text_soft,
                cx,
            )
        });
        div()
            .child(
                div()
                    .text_size(px(13.5))
                    .line_height(px(19.))
                    .child(subject),
            )
            .children(body.map(|body| div().mt(px(6.)).line_height(px(18.5)).child(body)))
    }

    /// The branches and tags on the commit; a detached HEAD is a chip too.
    fn render_chips(&self, oid: &str, ui: UiColors, cx: &Context<Self>) -> Option<Div> {
        let (repo, _) = self.shown.as_ref()?;
        let git = self.git.read(cx);
        let refs = git.refs(*repo);
        let entry = git.repos().get(*repo)?;
        let detached =
            entry.status.branch.head.is_none() && entry.status.branch.oid.as_deref() == Some(oid);
        let labels = labels_at(&refs, oid);
        if labels.is_empty() && !detached {
            return None;
        }
        let chips = labels
            .into_iter()
            .map(|label| chip(label.name, ChipKind::of(label.kind, label.current), ui));
        Some(
            div()
                .mt(px(9.))
                .flex()
                .flex_wrap()
                .gap_1()
                .children(detached.then(|| chip("HEAD", ChipKind::Current, ui)))
                .children(chips),
        )
    }

    /// "8e0b0d1 ⧉  Parent b7d20f4".
    fn render_facts(&self, details: &CommitDetails, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let commit = &details.commit;
        let oid = commit.oid.clone();
        let repo = self.shown.as_ref().map_or(0, |(repo, _)| *repo);
        let parents = commit.parents.iter().enumerate().map(|(at, parent)| {
            let action = git::ShowCommitInLog {
                repo,
                oid: parent.clone(),
            };
            div()
                .id(("details-parent", at))
                .px(px(5.))
                .rounded(px(RADIUS_XS))
                .font_family(theme::code_font())
                .text_color(ui.accent_text)
                .cursor_pointer()
                .hover(move |style| style.bg(ui.accent_soft))
                .tooltip(ui::tooltip(tr("Go to Parent Commit"), None))
                .on_click(move |_, window, cx| window.dispatch_action(Box::new(action.clone()), cx))
                .child(parent.chars().take(7).collect::<String>())
        });
        let copy = match self.copied.showing() {
            true => IconName::Check,
            false => IconName::Copy,
        };
        div()
            .mt(px(9.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .child(
                div()
                    .font_family(theme::code_font())
                    .child(commit.short().to_string()),
            )
            .child(
                ui::icon_button("details-hash", copy, ui)
                    .tooltip(ui::tooltip(tr("Copy Revision Number"), None))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(oid.clone()));
                        this.copied.now(cx);
                    })),
            )
            .when(!commit.parents.is_empty(), |facts| {
                facts
                    .child(div().ml_1().text_color(ui.text_muted).child(trn(
                        commit.parents.len(),
                        "Parent",
                        "Parents",
                    )))
                    .children(parents)
            })
    }

    /// "› In 3 branches": a click shows their chips.
    fn render_branches(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let block = div()
            .mt(px(5.))
            .text_size(px(12.))
            .text_color(ui.text_muted);
        let branches = match &self.branches {
            None => return block.h(px(24.)),
            Some(Err(error)) => return block.child(error.clone()),
            Some(Ok(branches)) => branches,
        };
        let phrase = branches_phrase(branches.len());
        if branches.is_empty() {
            return block.py(px(3.)).child(phrase);
        }
        let open = self.branches_open;
        let refs = self
            .shown
            .as_ref()
            .map(|(repo, _)| self.git.read(cx).refs(*repo));
        let current = refs
            .as_ref()
            .and_then(|refs| refs.current())
            .map(|branch| branch.name.clone());
        let is_local = |name: &str| {
            refs.as_ref()
                .is_some_and(|refs| refs.local.iter().any(|local| local.name == name))
        };
        block
            .child(
                div()
                    .id("details-branches")
                    .h(px(24.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .cursor_pointer()
                    .hover(move |style| style.text_color(ui.foreground))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.branches_open = !this.branches_open;
                        cx.notify();
                    }))
                    .child(
                        icons::chevron(if open { 1. } else { 0. }, ui.text_muted)
                            .size(px(11.))
                            .flex_none(),
                    )
                    .child(phrase),
            )
            .when(open, |block| {
                let chips = branches.iter().map(|name| {
                    let kind = match is_local(name) {
                        true => RefKind::Local,
                        false => RefKind::Remote,
                    };
                    let current = current.as_deref() == Some(name.as_str());
                    chip(name.clone(), ChipKind::of(kind, current), ui)
                });
                block.child(div().py_1().flex().flex_wrap().gap_1().children(chips))
            })
    }

    /// Several commits chosen: their subjects, the newest first.
    fn render_several(commits: &[CommitDetails], ui: UiColors) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_size(px(13.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(trn(commits.len(), "{n} commit", "{n} commits")),
            )
            .children(commits.iter().map(|details| {
                let commit = &details.commit;
                div()
                    .flex()
                    .gap_2()
                    .whitespace_nowrap()
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(SMALL))
                            .font_family(theme::code_font())
                            .text_color(ui.text_muted)
                            .child(commit.short().to_string()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(commit.summary.clone()),
                    )
            }))
    }
}

fn avatar(name: &str, ui: UiColors) -> Div {
    let letters: SharedString = initials(name).into();
    div()
        .flex_none()
        .size(px(AVATAR))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(ui.accent_soft)
        .text_color(ui.accent_text)
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(letters)
}
