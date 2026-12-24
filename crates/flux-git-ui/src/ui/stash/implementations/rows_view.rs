use flux_git::FileStatus;
use gpui::prelude::*;
use gpui::{
    Action, AnyElement, App, ClickEvent, Context, Div, Focusable, FontWeight, MouseButton,
    MouseDownEvent, Render, SharedString, Window, div, px,
};

use crate::commit_panel::{row_id, selection};
use crate::model::stash::{StashRowKind, age, now_seconds, stash_place, stash_title};
use crate::ui::stash::{Clear, Drop, Refresh, StashPanel, UnstashAsBranch, chevron};
use crate::{self as git};
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, file_icon, icon};
use flux_base::motion::{self, Appear, unfold_style};
use flux_base::theme::{self, Theme};

pub(in crate::ui::stash) const ROW_HEIGHT: f32 = 26.;

/// Rows are inset from the island's edges; the highlight is a rounded box inside the row.
pub(in crate::ui::stash) const ROW_INSET: f32 = 6.;

pub(in crate::ui::stash) const ROW_PADDING: f32 = 6.;

pub(in crate::ui::stash) const INDENT: f32 = 14.;

const ROW_GROUP: &str = "stash-row";

impl StashPanel {
    /// The tab's toolbar (the commit window shows it under its tabs): its buttons act on the list.
    pub fn toolbar(&self, window: &Window, cx: &App) -> Div {
        let ui = Theme::ui(cx);
        let has_stash = self.selected_stash().is_some();
        let any = !self.rows.is_empty();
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
        div()
            .flex()
            .items_center()
            .gap_0p5()
            .child(button(
                "stash-new",
                IconName::Stash,
                tr("Stash Changes…"),
                Box::new(git::StashChanges),
                true,
            ))
            .child(button(
                "stash-refresh",
                IconName::Refresh,
                tr("Refresh"),
                Box::new(Refresh),
                true,
            ))
            .child(div().w_1())
            .child(button(
                "stash-branch",
                IconName::Branch,
                tr("Unstash as Branch…"),
                Box::new(UnstashAsBranch),
                has_stash,
            ))
            .child(button(
                "stash-drop",
                IconName::Minus,
                tr("Drop…"),
                Box::new(Drop),
                has_stash,
            ))
            .child(button(
                "stash-clear",
                IconName::Trash,
                tr("Clear…"),
                Box::new(Clear),
                any,
            ))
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
        let selected = self.selected.as_ref() == Some(&row.key);
        let now = now_seconds();
        let (glyph, name, name_color, detail): (AnyElement, String, gpui::Hsla, Option<String>) =
            match &row.kind {
                StashRowKind::Repo { name, count } => (
                    icon(IconName::Branch, ui.violet)
                        .size(px(14.))
                        .into_any_element(),
                    name.clone(),
                    ui.foreground,
                    Some(count.to_string()),
                ),
                // The message takes the room; the branch is in the footer and the tooltip.
                StashRowKind::Stash(stash) => (
                    icon(IconName::Stash, ui.amber)
                        .size(px(14.))
                        .into_any_element(),
                    stash_title(stash),
                    ui.foreground,
                    Some(age(now, stash.time)),
                ),
                StashRowKind::File(file) => {
                    let (dir, name) = match file.path.rsplit_once('/') {
                        Some((dir, name)) => (Some(dir.to_string()), name.to_string()),
                        None => (None, file.path.clone()),
                    };
                    (
                        file_icon(&name, &ui).render().into_any_element(),
                        name,
                        git::status_color(file.status, &ui),
                        dir,
                    )
                }
                StashRowKind::Note(text) => (div().into_any_element(), text.clone(), ui.dim, None),
            };
        let strike = matches!(
            &row.kind,
            StashRowKind::File(file) if file.status == FileStatus::Deleted
        );
        let group_row = matches!(row.kind, StashRowKind::Repo { .. });
        let tooltip = match &row.kind {
            StashRowKind::Stash(stash) => {
                Some(format!("{}\n{}", stash.message, stash_place(stash)))
            }
            _ => None,
        };
        let key = row.key.clone();
        let id = row_id(&key);
        let arrived = self
            .arrivals
            .get(&key)
            .map_or(1., |since| motion::animate(*since, motion::SMOOTH, window));
        let (click, secondary) = (key.clone(), key);
        let body = div()
            // An id: the hover backdrop fades.
            .id(("stash-row-body", id))
            .size_full()
            .flex()
            .items_center()
            .gap_1p5()
            .pl(px(ROW_PADDING + row.depth as f32 * INDENT))
            .pr_2()
            .rounded(px(RADIUS_SM))
            .when(!selected, |body| {
                body.group_hover(ROW_GROUP, move |style| style.bg(ui.hover))
            })
            .child(chevron(
                row.expandable(),
                self.disclosure.chevron(&row.key, row.expanded, window),
                ui,
            ))
            .child(glyph)
            .child(
                div()
                    .min_w_0()
                    // A stash's message takes the room (its age goes to the right edge); a file's
                    // directory follows its name, as in the Commit tab.
                    .when(!matches!(row.kind, StashRowKind::File(_)), |name| {
                        name.flex_1()
                    })
                    .truncate()
                    .text_color(name_color)
                    .when(group_row, |name| name.font_weight(FontWeight::MEDIUM))
                    .when(strike, |name| name.line_through())
                    .child(name),
            )
            .children(detail.map(|detail| {
                div()
                    .flex_none()
                    .min_w_0()
                    .max_w(px(120.))
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(detail)
            }));
        let body = selection(body, ("stash-row-selected", id), selected, focused, ui);
        let row = div()
            .id(index)
            .group(ROW_GROUP)
            .h(px(ROW_HEIGHT))
            .w_full()
            .px(px(ROW_INSET))
            .whitespace_nowrap()
            .when_some(tooltip, |row, text| row.tooltip(ui::tooltip(text, None)))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.click_row(click.clone(), event.click_count(), window, cx)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.secondary_click(Some(secondary.clone()), event.position, window, cx)
                }),
            )
            .child(body);
        let unfold = self.disclosure.unfold(index, window).min(arrived);
        unfold_style(row, unfold).into_any_element()
    }

    /// No stashes, no repository, or still reading: it fades in (each of them).
    pub(in crate::ui::stash) fn render_empty(&self, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let git = self.git.read(cx);
        let (id, glyph, title, hint, button) =
            if git.is_discovering() || (self.loading && self.rows.is_empty()) {
                (
                    0usize,
                    IconName::Refresh,
                    tr("Reading stashes…"),
                    None,
                    false,
                )
            } else if git.repos().is_empty() {
                (
                    1,
                    IconName::Branch,
                    tr("No Git repository"),
                    Some(SharedString::from(trf(
                        "Open a folder with a repository: {0}",
                        &[&flux_base::keymap::shortcut("workspace::Open", "cmd-o")],
                    ))),
                    false,
                )
            } else {
                (
                    2,
                    IconName::Stash,
                    tr("No stashes"),
                    Some(tr("Put local changes aside to come back to them later").into()),
                    true,
                )
            };
        let empty = div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_2()
            .px_4()
            .child(icon(glyph, ui.dim).size(px(20.)))
            .child(div().text_color(ui.text_muted).child(title))
            .children(hint.map(|hint| {
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .text_center()
                    .child(hint)
            }))
            .when(button, |empty| {
                empty.child(div().pt_1().child(
                    ui::text_button("stash-empty-new", tr("Stash Changes…"), false, ui).on_click(
                        |_, window, cx| window.dispatch_action(Box::new(git::StashChanges), cx),
                    ),
                ))
            });
        Appear::fade().apply(("stash-empty", id), empty)
    }

    /// Under the list: the selected stash (its name and branch) and Apply / Pop.
    pub(in crate::ui::stash) fn render_footer(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let selected = self.selected_stash();
        let enabled = selected.is_some();
        let caption = selected.as_ref().map(|(_, stash)| stash_place(stash));
        div()
            .flex_none()
            .px_2()
            .pt_2()
            .pb_2()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .h(px(18.))
                    .px_1()
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(caption.unwrap_or_else(|| tr("Select a stash").to_string())),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        ui::primary_button("stash-apply", tr("Apply"), enabled, ui)
                            .tooltip(ui::tooltip(
                                tr("Apply the stash and keep it in the list"),
                                None,
                            ))
                            .when(enabled, |button| {
                                button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                    this.apply(false, window, cx)
                                }))
                            }),
                    )
                    .child(
                        ui::text_button("stash-pop", tr("Pop"), false, ui)
                            .tooltip(ui::tooltip(
                                tr("Apply the stash and drop it from the list"),
                                None,
                            ))
                            .when(!enabled, |button| button.opacity(0.5))
                            .when(enabled, |button| {
                                button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                    this.apply(true, window, cx)
                                }))
                            }),
                    ),
            )
    }
}
