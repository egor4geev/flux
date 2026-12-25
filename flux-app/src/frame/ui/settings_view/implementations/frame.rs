//! The window itself: the header, the sidebar, the page or what covers it.

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, DismissEvent, Div, Focusable as _, FontWeight, IntoElement, Render,
    SharedString, Window, div, px,
};

use crate::app::memory_settings::ShowMemoryReport;
use crate::base::components::{self as ui, NoticeKind};
use crate::base::icons::{IconName, icon};
use crate::base::motion;
use crate::base::params;
use crate::base::settings;
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::model::settings_view::Section;
use crate::frame::ui::settings_view::{About, Body, Page, SettingsView};
use crate::i18n::{tr, trf};

/// The window's size; a small Flux window gets a smaller one, with a margin around it.
const WIDTH: f32 = 1120.;

const HEIGHT: f32 = 800.;

/// The margin between Settings and the sides of a small window.
const MARGIN: f32 = 16.;

/// The gap above the status bar: Settings end before it, unless the window is too low for that.
const BOTTOM_GAP: f32 = 8.;

const LOW: f32 = 600.;

/// Where the window begins, right under the title bar: higher than other dialogs, which it is taller
/// than.
const TOP: f32 = 56.;

/// A window narrower than this has a narrower sidebar and margins.
const NARROW: f32 = 760.;

/// The text of the window.
const TEXT_SIZE: f32 = 13.;

/// The columns of a page.
const COLUMN: f32 = 720.;

const WIDE_COLUMN: f32 = 780.;

/// The longest line of a page's first sentence.
const LEAD_WIDTH: f32 = 660.;

/// A page coming in rises from this far below as it fades in.
const PAGE_RISE: f32 = 8.;

/// A page's name, and what is at the right end of its line.
pub(super) fn title_row(title: impl Into<SharedString>, side: Option<AnyElement>) -> Div {
    div()
        .w_full()
        .min_h(px(28.))
        .mb_1()
        .flex()
        .items_center()
        .gap_3()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(theme::TEXT_XL))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.into()),
        )
        .children(side)
}

/// What a page is about, under its name.
pub(super) fn lead(text: impl IntoElement, ui: UiColors) -> Div {
    div()
        .max_w(px(LEAD_WIDTH))
        .mb(px(20.))
        .text_color(ui.text_muted)
        .child(text)
}

impl SettingsView {
    fn render_header(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let count: usize = self
            .changed(None, cx)
            .iter()
            .map(|(_, params)| params.len())
            .sum();
        let on = self.only_changed;
        let color = if on { ui.accent_text } else { ui.text_muted };
        let changed = div()
            .id("settings-changed")
            .flex_none()
            .h(px(28.))
            .px(px(10.))
            .mr_1()
            .flex()
            .items_center()
            .gap_1p5()
            .rounded(px(ui::RADIUS_SM))
            .cursor_pointer()
            .text_size(px(theme::TEXT_SM))
            .text_color(color)
            .when(on, |button| button.bg(ui.accent_soft))
            .when(!on, |button| {
                button.hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
            })
            .tooltip(ui::tooltip(tr("Show only the changed parameters"), None))
            .on_click(cx.listener(|this, _, _, cx| this.toggle_changed(cx)))
            .child(icon(IconName::Filter, color).size(px(14.)))
            .child(tr("Changed"))
            .when(count > 0, |button| {
                button.child(
                    div()
                        .min_w(px(17.))
                        .h(px(17.))
                        .px(px(5.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(9.))
                        .bg(if on {
                            UiColors::tint(ui.accent, 0.22)
                        } else {
                            ui.pressed
                        })
                        .text_size(px(theme::TEXT_XS))
                        .child(count.to_string()),
                )
            });
        div()
            .flex_none()
            .h(px(46.))
            .pl_4()
            .pr(px(10.))
            .flex()
            .items_center()
            .gap(px(9.))
            .bg(ui.island)
            .rounded_t(px(ui::RADIUS_XL - 1.))
            .border_b_1()
            .border_color(ui.divider)
            .child(icon(IconName::Settings, ui.text_muted).size(px(17.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Settings")),
            )
            .child(changed)
            .child(
                ui::icon_button("settings-close", IconName::Close, ui)
                    .tooltip(ui::tooltip(tr("Close"), None))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
            )
    }

    /// `settings.json` can't be read: what that means, and the way to the place.
    fn render_broken(&self, cx: &mut Context<Self>) -> Option<Div> {
        let ui = Theme::ui(cx);
        let error = settings::file_error(cx)?;
        let place = if error.line > 0 {
            trf(
                "Can’t read settings.json — line {0}, column {1}.",
                &[&error.line, &error.column],
            )
        } else {
            tr("Can’t read settings.json.").to_string()
        };
        let text = div()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(place))
            .child(tr(
                "Flux keeps the last settings it read and doesn’t write the file until it is fixed: what you change here lasts until you quit.",
            ));
        Some(
            ui::notice(NoticeKind::Error, "", ui)
                .mb(px(20.))
                .items_center()
                .child(div().w_full().min_w_0().child(text))
                .child(
                    ui::text_button("open-settings-file", tr("Open File"), false, ui).on_click(
                        cx.listener(|this, _, window, cx| this.open_settings_file(window, cx)),
                    ),
                ),
        )
    }

    /// The page's name, its first sentence and the way back to its defaults, for a page that leaves
    /// them to the window ([`Page::lead`]).
    fn render_title(&self, page: &Page, cx: &mut Context<Self>) -> Option<Div> {
        let ui = Theme::ui(cx);
        let text = page.lead.clone()?;
        let section = page.section.clone();
        let changed = !self.changed(Some(&section), cx).is_empty();
        let reset = changed.then(|| {
            ui::text_button("reset-section", tr("Reset Section"), false, ui)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.ask_reset(Some(section.clone()), window, cx)
                }))
                .into_any_element()
        });
        Some(
            div()
                .child(title_row(page.title.clone(), reset))
                .child(if text.is_empty() {
                    div().h(px(12.))
                } else {
                    lead(text, ui)
                }),
        )
    }

    fn render_page(
        &mut self,
        page: Page,
        side: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let content = match page.body {
            Body::Drawn(draw) => draw(self, &page.section, window, cx),
            Body::View { .. } => match self.page_view(&page, window, cx) {
                Some(view) => view.into_any_element(),
                None => div().into_any_element(),
            },
        };
        // A page coming in fades in rising a little, once: keyed by the section, so the page shown
        // doesn't play it again when it redraws.
        let appear = motion::Appear::slide(0., PAGE_RISE).curve(motion::POP);
        let key = SharedString::from(format!("settings-page-{}", page.section.key()));
        let broken = self.render_broken(cx);
        if page.whole {
            // It scrolls its parts apart (the plugin manager).
            return div()
                .size_full()
                .flex()
                .flex_col()
                .children(
                    broken.map(|broken| div().flex_none().px(px(side)).pt(px(16.)).child(broken)),
                )
                .child(appear.apply(
                    key,
                    div().flex_1().min_h_0().flex().flex_col().child(content),
                ))
                .into_any_element();
        }
        let title = self.render_title(&page, cx);
        let width = if page.wide { WIDE_COLUMN } else { COLUMN };
        // Each page keeps where it was scrolled to while the search covers it.
        div()
            .id(SharedString::from(format!(
                "settings-content-{}",
                page.section.key()
            )))
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.page_scroll(&page.section))
            .px(px(side))
            .pt(px(26.))
            .pb(px(34.))
            .child(
                div()
                    .w_full()
                    .max_w(px(width))
                    .mx_auto()
                    .children(broken)
                    .child(appear.apply(key, div().children(title).child(content))),
            )
            .into_any_element()
    }

    /// The found or the changed parameters, in the place of a page.
    fn render_list(&self, content: AnyElement, side: f32, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("settings-list")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.list_scroll)
            .px(px(side))
            .pt(px(26.))
            .pb(px(34.))
            .child(
                div()
                    .w_full()
                    .max_w(px(COLUMN))
                    .mx_auto()
                    .children(self.render_broken(cx))
                    .child(content),
            )
            .into_any_element()
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let viewport = window.viewport_size();
        let narrow = f32::from(viewport.width) < NARROW;
        let side = if narrow { 18. } else { 40. };
        self.search_focused = self.search.focus_handle(cx).is_focused(window);
        // Known only after the first frame: the row asked for is brought into view in the next one.
        if self.reveal && self.nav_scroll.bounds().size.height <= px(0.) {
            window.request_animation_frame();
        }
        let searching = !self.query.is_empty();
        let found = self.findings(cx);
        let counts: Vec<(Section, usize)> = found
            .iter()
            .map(|(page, finding)| (page.section.clone(), finding.hits.len()))
            .collect();
        let content = if searching {
            let found = self.render_found(found, cx);
            self.render_list(found, side, cx)
        } else if self.only_changed {
            let changed = self.render_changed(cx);
            self.render_list(changed, side, cx)
        } else {
            let page = self
                .page(&self.section, cx)
                .or_else(|| self.page(&Section::Plugins, cx));
            match page {
                Some(page) => self.render_page(page, side, window, cx),
                None => div().into_any_element(),
            }
        };
        let width = WIDTH.min(f32::from(viewport.width) - 2. * MARGIN);
        let bottom = match f32::from(viewport.height) < LOW {
            true => MARGIN,
            false => ui::metrics(cx).status_bar + BOTTOM_GAP,
        };
        let height = HEIGHT.min(f32::from(viewport.height) - TOP - bottom);
        let sidebar = self
            .render_sidebar(searching.then_some(counts.as_slice()), narrow, cx)
            .into_any_element();
        // What Tab scrolls: the page, or the found and the changed parameters over it.
        let scroll = match self.covered() {
            true => self.list_scroll.clone(),
            false => self.page_scroll(&self.section.clone()),
        };
        params::keyboard(ui::window(ui), scroll)
            .key_context("Settings")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::dismiss))
            .on_action(cx.listener(Self::find))
            .on_action(
                cx.listener(|this, _: &About, window, cx| {
                    this.go(Section::About, None, window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &ShowMemoryReport, window, cx| {
                this.go(Section::Memory, None, window, cx)
            }))
            .text_size(px(TEXT_SIZE))
            // Dialogs stand in the middle of the window; this one is between the title bar and the status bar.
            .mt(px(TOP - bottom))
            .w(px(width))
            .h(px(height))
            .child(self.render_header(cx))
            .child(
                div().flex_1().min_h_0().flex().child(sidebar).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .bg(ui.editor)
                        .rounded_br(px(ui::RADIUS_XL - 1.))
                        .child(content),
                ),
            )
    }
}
