//! What stands around a slide: the landscape over it and the bar under it.

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, FontWeight, SharedString, Window, div, img, px,
};

use crate::base::components as ui;
use crate::base::icons::{self, IconName};
use crate::base::landscape::{Surface, landscape};
use crate::base::motion::{self, TransitionExt as _};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::tr;
use crate::welcome::ui::guide::{
    BUTTON_HEIGHT, Chapter, SLIDES, Slide, WelcomeGuide, bar_button, by_tab,
};
use crate::welcome::ui::{appearance, finish, intro, opening, shortcuts, tour};

/// The landscape over a spacious slide and over the others: a share of the window's height, and its
/// limits.
const TALL: (f32, f32, f32) = (0.393, 120., 246.);

const LOW: (f32, f32, f32) = (0.131, 56., 82.);

const LOGO: f32 = 74.;

/// The logo over a landscape less tall than this one.
const SMALL_LOGO: f32 = 58.;

/// A window narrower than this has no room for the chapters' names.
const NARROW: f32 = 640.;

impl WelcomeGuide {
    /// The guide in its window: the landscape, the slide, the bar.
    pub(in crate::welcome::ui::guide) fn render_guide(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let content = self.render_slide(window, cx);
        // A slide comes in from the side it is on, fading in — keyed by the slide, it plays the
        // first frame the slide shows. Painted only: the slide is laid out in its place, and takes
        // the mouse there, from the start.
        let page = div().w_full().child(content);
        let page = if self.moving {
            let id = SharedString::from(format!("welcome-page-{}", self.slide.id()));
            motion::Appear::slide(motion::SLIDE * self.direction, 0.).apply(id, page)
        } else {
            page.into_any_element()
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.render_head(window, cx))
            .child(
                div()
                    .id("welcome-slide")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.page)
                    .px(px(34.))
                    .pt(px(4.))
                    .pb(px(18.))
                    .child(page),
            )
            .child(self.render_bar(window, cx))
            .into_any_element()
    }

    fn render_slide(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.slide {
            Slide::Welcome => intro::render(cx),
            Slide::Appearance => appearance::render(self, cx),
            Slide::Opening => opening::render(cx),
            Slide::Languages => self.languages.clone().into_any_element(),
            Slide::Agents => self.agents.clone().into_any_element(),
            Slide::Tour(tour) => tour::render(tour, self, cx),
            Slide::Shortcuts => shortcuts::render(cx),
            Slide::Finish => finish::render(self, window, cx),
        }
    }

    /// The landscape: with the logo on it, or folded to a strip.
    fn render_head(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let spacious = self.slide.spacious();
        let height = f32::from(window.viewport_size().height);
        let within = |(share, least, most): (f32, f32, f32)| (height * share).clamp(least, most);
        let (tall, low) = (within(TALL), within(LOW));
        let logo = if tall < 200. { SMALL_LOGO } else { LOGO };
        div()
            .relative()
            .flex_none()
            .w_full()
            .overflow_hidden()
            .children(landscape(Surface::FirstRun, window, cx))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(img(icons::LOGO).size(px(logo)).with_transition(
                        "welcome-logo",
                        if spacious { 1. } else { 0. },
                        motion::SMOOTH,
                        |logo, shown| logo.opacity(shown),
                    )),
            )
            .with_transition(
                "welcome-head",
                if spacious { tall } else { low },
                motion::SMOOTH,
                |head, height| head.h(px(height)),
            )
    }

    /// The label of the main button: Get Started, Next, or what the slide says (Install 4 and
    /// Continue); none on "All set" (its own buttons lead on).
    fn next_label(&self, cx: &App) -> Option<SharedString> {
        match self.slide {
            _ if self.reference => Some(tr("Close").into()),
            Slide::Welcome => Some(tr("Get Started").into()),
            Slide::Languages => Some(
                self.languages
                    .read(cx)
                    .next_label()
                    .unwrap_or_else(|| tr("Next").into()),
            ),
            Slide::Finish => None,
            _ => Some(tr("Next").into()),
        }
    }

    /// The bar under the slide: the way back, the steps, the way forward. The keys opened as a
    /// reference sheet (Help → Keyboard Shortcuts) offer the whole guide and Close.
    fn render_bar(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let leads = self.leads(window);
        let next = self.next_label(cx).map(|label| {
            let button = ui::primary_button("welcome-next", label, true, ui)
                .h(px(BUTTON_HEIGHT))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.next(window, cx)));
            ui::focus_halo(button, "welcome-next-focus", leads, ui)
        });
        let narrow = window.viewport_size().width < px(NARROW);
        let steps = (!self.reference).then(|| self.render_steps(narrow, ui, cx));
        let side = || div().flex_1().flex().items_center().gap(px(2.));
        div()
            .flex_none()
            .px(px(18.))
            .py(px(12.))
            .flex()
            .items_center()
            .gap(px(12.))
            .border_t_1()
            .border_color(ui.divider)
            .child(side().children(self.render_way_back(ui, cx)))
            .children(steps)
            .child(side().justify_end().children(next))
    }

    fn render_way_back(&self, ui: UiColors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let button = |id, icon, label| bar_button(id, icon, label, ui);
        if self.reference {
            let guide = button("welcome-whole-guide", None, tr("Welcome Guide"));
            let guide = guide.on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.show(Slide::Welcome, window, cx)
            }));
            return vec![guide.into_any_element()];
        }
        if self.slide == Slide::Welcome {
            let later = button("welcome-later", None, tr("Later"))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.close(window, cx)));
            return vec![later.into_any_element()];
        }
        let back = button("welcome-back", Some(IconName::ArrowLeft), tr("Back"))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.previous(window, cx)));
        let mut buttons = vec![back.into_any_element()];
        if self.slide != Slide::Finish {
            let skip = button("welcome-skip", None, tr("Skip"))
                .text_color(ui.text_muted)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.skip(window, cx)));
            buttons.push(skip.into_any_element());
        }
        buttons
    }

    /// The steps of the chapter as dots, the other chapters by their names. A dot leads to its slide,
    /// a name to the chapter's first one.
    fn render_steps(&self, narrow: bool, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let chapters = Chapter::ALL.into_iter().filter_map(|chapter| {
            let here = self.slide.chapter() == chapter;
            let slides: Vec<Slide> = SLIDES
                .into_iter()
                .filter(|slide| slide.chapter() == chapter)
                .collect();
            if here && slides.len() > 1 {
                let dots = slides
                    .into_iter()
                    .map(|slide| self.render_dot(slide, ui, cx));
                return Some(div().flex().children(dots).into_any_element());
            }
            if narrow && !here {
                return None;
            }
            let id = SharedString::from(format!("welcome-chapter-{chapter:?}"));
            let name = div()
                .id(id)
                .h(px(26.))
                .px(px(8.))
                .flex()
                .items_center()
                .rounded(px(ui::RADIUS_SM))
                .cursor_pointer()
                .whitespace_nowrap()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .when(here, |name| {
                    name.text_color(ui.accent_text)
                        .font_weight(FontWeight::MEDIUM)
                })
                .when(!here, |name| {
                    name.hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.show(chapter.first_slide(), window, cx)
                }))
                .child(chapter.title());
            Some(by_tab(name, ui).into_any_element())
        });
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(2.))
            .children(chapters)
    }

    /// The dot of the slide shown is long and bright: the next one grows as this one shrinks back.
    fn render_dot(&self, slide: Slide, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let on = slide == self.slide;
        let (rest, accent) = (UiColors::tint(ui.text_muted, 0.45), ui.accent);
        let dot = div()
            .id(SharedString::from(format!("welcome-dot-{}", slide.id())))
            .h(px(26.))
            .px(px(5.))
            .flex()
            .items_center()
            .rounded(px(ui::RADIUS_XS))
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .tooltip(ui::tooltip(slide.title(), None))
            .child(div().h(px(6.)).rounded(px(3.)).with_transition(
                "welcome-dot-pill",
                if on { 1. } else { 0. },
                motion::SMOOTH,
                move |dot, on| {
                    dot.w(px(motion::lerp(6., 16., on)))
                        .bg(motion::mix(rest, accent, on))
                },
            ))
            .on_click(
                cx.listener(move |this, _: &ClickEvent, window, cx| this.show(slide, window, cx)),
            );
        by_tab(dot, ui).into_any_element()
    }
}
