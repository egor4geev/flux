//! What stands instead of a page: the found parameters and the changed ones, by their pages.

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Div, Pixels, SharedString, Window, canvas, div, point, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::params::{Param, ParamRow, card, column, marked};
use crate::base::theme::{self, Theme};
use crate::frame::model::settings_view::{Finding, Hit, Searched, Section, fault, find};
use crate::frame::ui::settings_view::implementations::frame::{lead, title_row};
use crate::frame::ui::settings_view::implementations::navigation::place_of;
use crate::frame::ui::settings_view::{Page, SettingsView};
use crate::i18n::{tr, trf, trn};

/// The distance kept between the chosen answer and the edge of the list.
const MARGIN: f32 = 60.;

impl SettingsView {
    /// Where a page is: "Agents › Claude Code".
    fn path(page: &Page, pages: &[Page]) -> SharedString {
        let parent = page.parent.as_ref().and_then(|parent| {
            let parent = pages.iter().find(|page| page.section == *parent)?;
            Some(format!("{} › ", parent.title))
        });
        let group = page.group.label();
        format!("{group} › {}{}", parent.unwrap_or_default(), page.title).into()
    }

    fn searched_pages(&self, pages: &[Page], cx: &App) -> Vec<Searched> {
        let searched = |page: &Page| Searched {
            group: page.group,
            title: page.title.clone(),
            lead: page.lead.clone().unwrap_or_default(),
            path: Self::path(page, pages),
            params: (page.params)(self, &page.section, cx),
            extras: (page.extras)(self, &page.section, cx),
        };
        pages.iter().map(searched).collect()
    }

    /// A mistake in how the pages are declared stops a debug build here.
    pub(super) fn check_pages(&self, cx: &App) {
        if cfg!(debug_assertions)
            && let Some(fault) = fault(&self.searched_pages(&self.pages(cx), cx))
        {
            panic!("the pages of Settings: {fault}");
        }
    }

    /// The answers of the search with their pages.
    pub(super) fn findings(&self, cx: &App) -> Vec<(Page, Finding)> {
        if self.query.is_empty() {
            return Vec::new();
        }
        let pages = self.pages(cx);
        let searched = self.searched_pages(&pages, cx);
        find(&self.query, searched)
            .into_iter()
            .map(|finding| (pages[finding.page].clone(), finding))
            .collect()
    }

    /// The changed parameters with their pages; of one page, when it is named.
    pub(super) fn changed(&self, of: Option<&Section>, cx: &App) -> Vec<(Page, Vec<Param>)> {
        self.pages(cx)
            .into_iter()
            .filter(|page| of.is_none_or(|section| page.section == *section))
            .filter_map(|page| {
                let mut params = (page.params)(self, &page.section, cx);
                params.retain(Param::changed);
                (!params.is_empty()).then_some((page, params))
            })
            .collect()
    }

    /// The found parameters with live controls, and the places and pages found with them.
    pub(super) fn render_found(
        &self,
        found: Vec<(Page, Finding)>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let total: usize = found.iter().map(|(_, finding)| finding.hits.len()).sum();
        if total == 0 {
            return ui::empty_state(
                IconName::Search,
                tr("Nothing found"),
                tr("Try another word or open a section on the left."),
                ui,
            )
            .child(
                div().pt_2().child(
                    ui::text_button("clear-search", tr("Clear the search"), false, ui)
                        .on_click(cx.listener(|this, _, window, cx| this.clear_search(window, cx))),
                ),
            )
            .into_any_element();
        }
        let chosen = self.chosen.min(total - 1);
        let pages = self.pages(cx);
        let mut number = 0;
        let groups: Vec<_> = found
            .into_iter()
            .map(|(page, finding)| {
                let path = marked(Self::path(&page, &pages), &self.query, ui).into_any_element();
                let rows: Vec<AnyElement> = finding
                    .hits
                    .into_iter()
                    .map(|hit| {
                        let selected = number == chosen;
                        number += 1;
                        let row = self.found_row(&page, hit, selected, cx);
                        div()
                            .relative()
                            .children(selected.then(|| self.kept_in_view()))
                            .child(row)
                            .into_any_element()
                    })
                    .collect();
                self.of_page(&page, path, card(rows, ui), cx)
            })
            .collect();
        let told = trn(total, "{n} match", "{n} matches");
        let query = self.search.read(cx).text();
        let told = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x_1()
            .child(trf("“{0}” · {1}.", &[&query.trim(), &told]))
            .child(ui::keys("↑", ui))
            .child(ui::keys("↓", ui))
            .child(tr("choose,"))
            .child(ui::keys("↵", ui))
            .child(tr("shows it in its section."));
        div()
            .child(title_row(tr("Results"), None))
            .child(lead(told, ui))
            .child(column().children(groups))
            .into_any_element()
    }

    /// An answer as a row; its name leads to its place.
    fn found_row(
        &self,
        page: &Page,
        hit: Hit,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let view = cx.weak_entity();
        let (section, place) = (page.section.clone(), place_of(&hit));
        let go = move |window: &mut Window, cx: &mut App| {
            let (section, place) = (section.clone(), place.clone());
            view.update(cx, |view, cx| view.go(section, place, window, cx))
                .ok();
        };
        let (id, label, hint) = match hit {
            Hit::Param(param) => {
                return ParamRow::new(*param)
                    .found(self.query.clone(), go)
                    .selected(selected)
                    .into_any_element();
            }
            Hit::Extra(extra) => (extra.id, extra.label, extra.hint),
            Hit::Page => (
                format!("page-{}", page.section.key()).into(),
                page.title.clone(),
                tr("Open the section").into(),
            ),
        };
        div()
            .id(id)
            .w_full()
            .min_h(px(44.))
            .px(px(14.))
            .py_2()
            .flex()
            .items_center()
            .gap_3()
            .rounded(px(ui::RADIUS_MD - 1.))
            .cursor_pointer()
            .when(selected, |row| row.bg(ui.accent_soft))
            .when(!selected, |row| row.hover(move |style| style.bg(ui.hover)))
            .on_click(move |_, window, cx| go(window, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(marked(label, &self.query, ui))
                    .when(!hint.is_empty(), |text| {
                        text.child(
                            div()
                                .mt(px(2.))
                                .text_size(px(11.5))
                                .text_color(ui.text_muted)
                                .child(marked(hint, &self.query, ui)),
                        )
                    }),
            )
            .child(icon(IconName::ChevronRight, ui.text_muted).size(px(14.)))
            .into_any_element()
    }

    /// Scrolls the list as far as the chosen answer asks, after the arrows.
    fn kept_in_view(&self) -> impl IntoElement + use<> {
        let (scroll, follow) = (self.list_scroll.clone(), self.follow_chosen.clone());
        canvas(
            move |bounds, window, _| {
                if !follow.take() {
                    return;
                }
                let view = scroll.bounds();
                let mut offset = scroll.offset();
                let shift = into_view((view.top(), view.bottom()), (bounds.top(), bounds.bottom()));
                if shift != px(0.) {
                    offset.y = (offset.y + shift).min(px(0.));
                    scroll.set_offset(point(offset.x, offset.y));
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    /// The changed parameters with their defaults.
    pub(super) fn render_changed(&self, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let changed = self.changed(None, cx);
        let total: usize = changed.iter().map(|(_, params)| params.len()).sum();
        if total == 0 {
            return ui::empty_state(
                IconName::CheckCircle,
                tr("All settings are as they came"),
                tr("The parameters you change will be listed here."),
                ui,
            )
            .child(
                div().pt_2().child(
                    ui::text_button("all-pages", tr("Show all sections"), false, ui)
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_changed(cx))),
                ),
            )
            .into_any_element();
        }
        let pages = self.pages(cx);
        let groups: Vec<_> = changed
            .into_iter()
            .map(|(page, params)| {
                let rows: Vec<ParamRow> = params
                    .into_iter()
                    .map(|param| {
                        let view = cx.weak_entity();
                        let (section, place) = (page.section.clone(), param.id.clone());
                        ParamRow::new(param).among_changed(move |window, cx| {
                            let (section, place) = (section.clone(), Some(place.clone()));
                            view.update(cx, |view, cx| view.go(section, place, window, cx))
                                .ok();
                        })
                    })
                    .collect();
                let path = Self::path(&page, &pages).into_any_element();
                self.of_page(&page, path, card(rows, ui), cx)
            })
            .collect();
        let reset = ui::text_button("reset-all", tr("Reset All"), true, ui)
            .on_click(cx.listener(|this, _, window, cx| this.ask_reset(None, window, cx)));
        div()
            .child(title_row(
                tr("Changed Parameters"),
                Some(reset.into_any_element()),
            ))
            .child(lead(
                trn(
                    total,
                    "{n} parameter differs from its default.",
                    "{n} parameters differ from their defaults.",
                ),
                ui,
            ))
            .child(column().children(groups))
            .into_any_element()
    }

    /// The rows of one page under its path, which opens it.
    fn of_page(&self, page: &Page, path: AnyElement, rows: Div, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let section = page.section.clone();
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_1p5()
            .child(
                div()
                    .id(SharedString::from(format!("path-{}", section.key())))
                    .max_w_full()
                    .ml(px(-6.))
                    .px_1p5()
                    .py(px(2.))
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .rounded(px(ui::RADIUS_XS))
                    .cursor_pointer()
                    .hover(move |style| style.bg(ui.hover))
                    .text_size(px(theme::TEXT_SM))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(ui.text_muted)
                    .tooltip(ui::tooltip(tr("Open the section"), None))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.go(section.clone(), None, window, cx)
                    }))
                    .child(page.icon.render(14., ui.text_muted, ui))
                    .child(div().min_w_0().truncate().child(path)),
            )
            .child(rows)
    }
}

/// How far a list moves for the row (its top and bottom) to come into the view with a margin; a row that
/// is in it moves nothing.
fn into_view(view: (Pixels, Pixels), row: (Pixels, Pixels)) -> Pixels {
    let margin = px(MARGIN);
    if row.0 < view.0 + margin {
        view.0 + margin - row.0
    } else if row.1 > view.1 - margin {
        view.1 - margin - row.1
    } else {
        px(0.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_moves_only_as_far_as_the_chosen_row_asks() {
        let moved = |top: f32, bottom: f32| into_view((px(100.), px(500.)), (px(top), px(bottom)));
        assert_eq!(moved(200., 244.), px(0.));
        assert_eq!(moved(440., 484.), px(-44.));
        assert_eq!(moved(110., 154.), px(50.));
    }
}
