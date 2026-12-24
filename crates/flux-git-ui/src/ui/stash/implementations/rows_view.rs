use gpui::prelude::*;
use gpui::{
    Action, AnyElement, App, ClickEvent, Context, Div, FontWeight, MouseButton, MouseDownEvent,
    SharedString, Window, div, point, px, relative,
};

use crate as git;
use crate::commit_panel::row_id;
use crate::model::stash::{StashFiles, StashRowKind, age, now_seconds, stash_place, stash_title};
use crate::ui::changed_files::ChangedFiles;
use crate::ui::rows::{self, GroupLine, RowLook};
use crate::ui::stash::{Drop, StashPanel, UnstashAsBranch};
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::motion::{self, Appear, unfold_style};
use flux_base::theme::{self, Theme};

/// Two lines: the message over the place and the age.
pub(in crate::ui::stash) const ROW_HEIGHT: f32 = 44.;

/// The rows keep away from the panel's sides.
pub(in crate::ui::stash) const INSET: f32 = 6.;

/// The files' part of the tab.
const FILES_SHARE: f32 = 0.4;

const FOOTER_BUTTON: f32 = 28.;

impl StashPanel {
    /// The tab's toolbar (the commit window shows it under its tabs): its buttons act on the list.
    pub fn toolbar(&self, panel: &gpui::Entity<Self>, window: &Window, cx: &App) -> Div {
        let ui = Theme::ui(cx);
        let has_stash = self.selected_stash().is_some();
        let focus = self.focus_handle.clone();
        let button = |id: &'static str,
                      name: IconName,
                      label: &'static str,
                      action: Box<dyn Action>,
                      enabled: bool| {
            let keys = ui::shortcut_in(action.as_ref(), &focus, window, cx);
            let focus = focus.clone();
            ui::icon_button(id, name, ui)
                .tooltip(ui::tooltip(label, keys))
                .when(!enabled, |button| button.opacity(0.4))
                .on_click(move |_, window, cx| {
                    if enabled {
                        window.focus(&focus);
                        window.dispatch_action(action.boxed_clone(), cx);
                    }
                })
        };
        let panel = panel.clone();
        div()
            .flex_1()
            .flex()
            .items_center()
            .gap_0p5()
            .child(button(
                "stash-new",
                IconName::Plus,
                tr("Stash Changes…"),
                Box::new(git::StashChanges),
                true,
            ))
            .child(div().flex_1())
            .child(button(
                "stash-drop",
                IconName::Trash,
                tr("Drop…"),
                Box::new(Drop),
                has_stash,
            ))
            .child(
                ui::icon_button("stash-more", IconName::More, ui)
                    .tooltip(ui::tooltip(tr("More Actions"), None))
                    .on_click(move |event, window, cx| {
                        let at = event.position() + point(px(0.), px(12.));
                        panel.update(cx, |panel, cx| panel.secondary_click(None, at, window, cx))
                    }),
            )
    }

    pub(in crate::ui::stash) fn render_row(
        &self,
        index: usize,
        focused: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(row) = self.rows.get(index) else {
            return div().into_any_element();
        };
        let look = RowLook {
            selected: self.selected.as_ref() == Some(&row.key),
            focused,
        };
        let (click, secondary) = (row.key.clone(), row.key.clone());
        let frame = rows::row(("stash-row", row_id(&row.key)), look, ui, cx)
            .h(px(ROW_HEIGHT))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.click_row(click.clone(), event.click_count(), window, cx)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.secondary_click(Some(secondary.clone()), event.position, window, cx)
                }),
            );
        let element = match &row.kind {
            StashRowKind::Repo { name, count } => rows::group(
                frame,
                GroupLine {
                    name: name.clone().into(),
                    count: Some(*count),
                    detail: None,
                    strong: true,
                    icon: None,
                    openness: self.disclosure.chevron(&row.key, row.expanded, window),
                    check: None,
                    indent: 0,
                },
                ui,
            ),
            StashRowKind::Stash(stash) => {
                let title = stash_title(stash);
                let place = format!(
                    "{} · {}",
                    stash_place(stash),
                    age(now_seconds(), stash.time)
                );
                frame.tooltip(ui::tooltip(title.clone(), None)).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .truncate()
                                .font_weight(FontWeight::MEDIUM)
                                .child(title),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(11.5))
                                .text_color(ui.text_muted)
                                .child(place),
                        ),
                )
            }
        };
        let arrived = self
            .arrivals
            .get(&row.key)
            .map_or(1., |since| motion::animate(*since, motion::SMOOTH, window));
        let unfold = self.disclosure.unfold(index, window).min(arrived);
        unfold_style(element, unfold).into_any_element()
    }

    /// "Files · 2" and the files of the selected stash.
    pub(in crate::ui::stash) fn render_files(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let count = self.files.read(cx).len();
        let quiet = |text: SharedString| {
            div()
                .px(px(14.))
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(text)
                .into_any_element()
        };
        let body = match &self.files_read {
            _ if self.shown.is_none() => quiet(tr("Select a stash").into()),
            StashFiles::Failed(error) => quiet(error.clone().into()),
            StashFiles::Ready if count == 0 => quiet(tr("No files").into()),
            _ => self.files.clone().into_any_element(),
        };
        div()
            .flex_none()
            .h(relative(FILES_SHARE))
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .h(px(32.))
                    .pl(px(14.))
                    .pr(px(8.))
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ui.text_soft)
                            .child(match count {
                                0 => tr("Files").to_string(),
                                count => trf("Files · {0}", &[&count.to_string()]),
                            }),
                    )
                    .when(count > 0, |head| {
                        head.children(ChangedFiles::tools(&self.files, ui, cx))
                    }),
            )
            .child(div().flex_1().min_h_0().child(body))
    }

    /// No stashes, no repository, or still reading: it fades in (each of them).
    pub(in crate::ui::stash) fn render_empty(&self, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let git = self.git.read(cx);
        if git.is_discovering() || self.loading {
            let bars = [170., 130., 190., 110.].map(|width| ui::skeleton(width, ui));
            let bars = div()
                .p(px(12.))
                .flex()
                .flex_col()
                .gap(px(16.))
                .children(bars);
            // A quick reading shows nothing in between.
            return Appear::fade()
                .delay(std::time::Duration::from_millis(200))
                .apply("stash-reading", bars);
        }
        if git.repos().is_empty() {
            let open = flux_base::keymap::shortcut("workspace::Open", "cmd-o");
            let hint = trf("Open a folder with a repository: {0}", &[&open]);
            let empty = ui::empty_state(IconName::Branch, tr("No Git repository"), hint, ui);
            return Appear::fade().apply("stash-no-repo", empty.size_full());
        }
        let hint = tr("Put local changes aside to come back to them later");
        let button = ui::text_button("stash-empty-new", tr("Stash Changes…"), false, ui)
            .on_click(|_, window, cx| window.dispatch_action(Box::new(git::StashChanges), cx));
        let empty = ui::empty_state(IconName::Stash, tr("No stashes"), hint, ui)
            .size_full()
            .child(button);
        Appear::fade().apply("stash-empty", empty)
    }

    /// Under the lists: Apply, Pop, and into a new branch.
    pub(in crate::ui::stash) fn render_footer(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let enabled = self.selected_stash().is_some();
        let run = |pop: bool| {
            cx.listener(move |this, _: &ClickEvent, window, cx| this.apply(pop, window, cx))
        };
        let (apply, pop) = (run(false), run(true));
        let focus = self.focus_handle.clone();
        div()
            .flex_none()
            .p(px(10.))
            .flex()
            .items_center()
            .gap(px(7.))
            .child(
                ui::primary_button("stash-apply", tr("Apply"), enabled, ui)
                    .h(px(FOOTER_BUTTON))
                    .flex_1()
                    .justify_center()
                    .tooltip(ui::tooltip(
                        tr("Apply the stash and keep it in the list"),
                        None,
                    ))
                    .when(enabled, |button| button.on_click(apply)),
            )
            .child(
                ui::text_button("stash-pop", tr("Pop"), false, ui)
                    .h(px(FOOTER_BUTTON))
                    .flex_1()
                    .justify_center()
                    .tooltip(ui::tooltip(
                        tr("Apply the stash and drop it from the list"),
                        None,
                    ))
                    .when(!enabled, |button| button.opacity(0.5))
                    .when(enabled, |button| button.on_click(pop)),
            )
            .child(
                ui::text_button("stash-branch", "", false, ui)
                    .h(px(FOOTER_BUTTON))
                    .w(px(FOOTER_BUTTON + 4.))
                    .px(px(0.))
                    .justify_center()
                    .child(icon(IconName::Branch, ui.text_soft).size(px(13.)))
                    .tooltip(ui::tooltip(tr("Unstash as Branch…"), None))
                    .when(!enabled, |button| button.opacity(0.5))
                    .when(enabled, |button| {
                        button.on_click(move |_, window, cx| {
                            window.focus(&focus);
                            window.dispatch_action(Box::new(UnstashAsBranch), cx)
                        })
                    }),
            )
    }
}
