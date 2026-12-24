use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, FocusHandle, Focusable, FontWeight, Render,
    SharedString, Window, WindowHandle, div, px,
};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::motion::{self, TransitionExt as _};
use crate::base::notifications::Notification;
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::title_bar;
use crate::i18n::tr;
use crate::welcome::actions::TryTask;
#[cfg(target_os = "macos")]
use crate::welcome::ui::guide::appkit;
use crate::welcome::ui::guide::{
    Chapter, Close, CloseWindow, HEIGHT, Mode, Next, OpenGuide, Previous, SLIDES, Slide, Start,
    Tour, WelcomeGuide, cta_button, free_room, ghost_button, reduce_motion, window_size,
    window_title,
};
use crate::welcome::ui::{
    agents, appearance, finish, intro, languages, shortcuts, tour, whats_new,
};
use crate::workspace::{self, Workspace};

/// The guide's key context: its own keys, the live tasks' keys.
pub const CONTEXT: &str = "WelcomeGuide";

/// The bar at the bottom: Back, the dots, Skip and Next.
pub const BAR_HEIGHT: f32 = 56.;

impl WelcomeGuide {
    pub(in crate::welcome::ui::guide) fn new(
        start: Start,
        first_launch: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle);
        let languages = cx.new(|cx| languages::LanguagesStep::new(window, cx));
        let claude = cx.new(|cx| agents::AgentStep::new(window, cx));
        // The theme, the look and the language change from this window and others: it redraws.
        let subscriptions = vec![
            cx.observe_global::<Theme>(|_, cx| cx.notify()),
            cx.observe_global::<crate::base::settings::Settings>(|_, cx| cx.notify()),
        ];
        // The red button closes the guide as Esc does: the start screen if nothing else is open.
        let this = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            this.update(cx, |guide, cx| guide.leave(cx)).ok();
            true
        });
        let mut guide = Self {
            focus_handle,
            mode: Mode::Guide,
            slide: Slide::Welcome,
            direction: 1.,
            moving: false,
            leaving: None,
            languages,
            claude,
            tasks: tour::Tasks::default(),
            finish: finish::Finish::load(cx),
            notes: None,
            first_launch,
            reference: false,
            left: false,
            sized_for: window.ui_scale(),
            title: window_title(start).into(),
            _subscriptions: subscriptions,
        };
        guide.go(start, window, cx);
        // The first slide is there with the window.
        guide.moving = false;
        guide.leaving = None;
        guide
    }

    /// Shows the slide (or What's New) `start` says.
    pub fn go(&mut self, start: Start, window: &mut Window, cx: &mut Context<Self>) {
        match start {
            Start::Slide(slide) => {
                let from_notes = self.mode == Mode::WhatsNew;
                self.mode = Mode::Guide;
                self.reference = false;
                self.show(slide, window, cx);
                if from_notes {
                    // What showed was the notes, not a slide: nothing to fade out.
                    self.leaving = None;
                }
            }
            Start::WhatsNew => {
                self.mode = Mode::WhatsNew;
                self.notes = whats_new::Notes::current();
                self.moving = false;
                self.leaving = None;
                window.focus(&self.focus_handle);
                cx.notify();
            }
        }
    }

    /// Shows a slide of the guide: it comes in from the side it is on.
    pub fn show(&mut self, slide: Slide, window: &mut Window, cx: &mut Context<Self>) {
        if slide != Slide::Shortcuts {
            self.reference = false;
        }
        if self.slide != slide {
            self.direction = if slide.index() > self.slide.index() {
                1.
            } else {
                -1.
            };
            self.moving = !reduce_motion();
            self.leaving = self.moving.then(|| motion::Leaving::new(self.slide));
            self.slide = slide;
        }
        if let Slide::Tour(tour) = slide {
            self.tasks.shown(tour);
        }
        window.focus(&self.focus_handle);
        // The render asks for the transition's frames (`request_animation_frame` works only while
        // a view draws).
        cx.notify();
    }

    /// Continue: the next slide (the chosen languages start installing on the way); after the last
    /// one — and in What's New — the guide closes.
    fn next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode == Mode::WhatsNew || self.reference {
            return self.close(window, cx);
        }
        if self.slide == Slide::Languages {
            self.languages
                .update(cx, |step, cx| step.install_chosen(window, cx));
        }
        match SLIDES.get(self.slide.index() + 1) {
            Some(next) => self.show(*next, window, cx),
            None => self.close(window, cx),
        }
    }

    fn previous(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode == Mode::WhatsNew || self.reference {
            return;
        }
        if let Some(index) = self.slide.index().checked_sub(1) {
            self.show(SLIDES[index], window, cx);
        }
    }

    /// Skip: the next chapter's first slide (Setup → the tour, the tour → "All set").
    fn skip(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(chapter) = self.slide.chapter().next() {
            self.show(chapter.first_slide(), window, cx);
        }
    }

    /// Closes the guide (Esc, ⌘W, "All set"'s buttons, Continue in What's New). Alone on the
    /// first launch, it leaves the start screen behind.
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave(cx);
        window.remove_window();
    }

    /// The guide is going away. Alone on the first launch, it opens the start screen (Flux starts
    /// there); any other last window going away quits Flux as usual. Closed before "All set" after
    /// it opened by itself, it leaves word where it lives (in Help).
    fn leave(&mut self, cx: &mut App) {
        if std::mem::replace(&mut self.left, true) {
            return;
        }
        let windows: Vec<WindowHandle<Workspace>> = cx
            .windows()
            .into_iter()
            .filter_map(|window| window.downcast::<Workspace>())
            .collect();
        let opened = if windows.is_empty() && self.first_launch {
            workspace::open_startup_windows(None, Vec::new(), cx)
        } else {
            None
        };
        let early = self.first_launch && self.mode == Mode::Guide && self.slide != Slide::Finish;
        if !early {
            return;
        }
        let front = cx
            .active_window()
            .and_then(|window| window.downcast::<Workspace>())
            .filter(|window| windows.contains(window));
        let Some(target) = opened.or(front).or_else(|| windows.first().copied()) else {
            return;
        };
        let hint = Notification::info(tr("The guide is always at hand"))
            .body(tr("Help → Welcome Guide"))
            .action(tr("Open Guide"), OpenGuide);
        target
            .update(cx, |workspace, _, cx| workspace.notify(hint, cx))
            .ok();
    }

    /// The guide's own keys (↵, ← →, Esc) are its: the focus is on the guide itself, not on
    /// something on a slide that takes keys (a terminal) — then the key goes on to that.
    fn has_keys(&self, window: &Window, cx: &mut Context<Self>) -> bool {
        let own = self.focus_handle.is_focused(window);
        if !own {
            cx.propagate();
        }
        own
    }

    fn try_task(&mut self, tour: Tour, cx: &mut Context<Self>) {
        if self.mode == Mode::Guide && self.slide == Slide::Tour(tour) {
            self.tasks.try_task(tour);
            cx.notify();
        }
    }

    /// The interface scale changed while the guide is open: the window takes the guide's size at
    /// the new scale (within the screen), around the same middle.
    fn follow_scale(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let scale = window.ui_scale();
        if (scale - self.sized_for).abs() < 0.001 {
            return;
        }
        self.sized_for = scale;
        let display = window.display(cx).map(|display| display.id());
        let size = window_size(scale, free_room(display, cx).size);
        let title = self.title.clone();
        // From a task of its own, outside any update of the app: AppKit resizes the window at once
        // and tells gpui, which then updates the window (as gpui's own `Window::resize` does).
        cx.spawn(async move |_, _| {
            #[cfg(target_os = "macos")]
            appkit::resize_centered(&title, f32::from(size.width), f32::from(size.height));
            #[cfg(not(target_os = "macos"))]
            let _ = (title, size);
        })
        .detach();
    }

    /// The window's title: the guide, the keys as a reference sheet, What's New.
    fn title(&self) -> &'static str {
        match self.mode {
            Mode::Guide if self.reference => tr("Keyboard Shortcuts"),
            Mode::Guide => tr("Welcome to Flux"),
            Mode::WhatsNew => tr("What's New in Flux"),
        }
    }

    /// The window's OS title in the current mode and language.
    fn follow_title(&mut self, window: &mut Window) {
        let title = self.title();
        if self.title.as_ref() != title {
            self.title = title.into();
            window.set_window_title(title);
        }
    }

    /// The content of `slide` (What's New in its mode).
    fn render_slide(
        &mut self,
        slide: Slide,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.mode == Mode::WhatsNew {
            return whats_new::render(self, window, cx);
        }
        match slide {
            Slide::Welcome => intro::render(self, window, cx),
            Slide::Appearance => appearance::render(self, window, cx),
            Slide::Languages => self.languages.clone().into_any_element(),
            Slide::Claude => self.claude.clone().into_any_element(),
            Slide::Tour(tour) => tour::render(tour, self, window, cx),
            Slide::Shortcuts => shortcuts::render(self, window, cx),
            Slide::Finish => finish::render(self, window, cx),
        }
    }

    /// The label of the main button at the bottom: Get Started, Continue, or what the slide says
    /// (Install 4 and Continue); none on "All set" (its own buttons lead on).
    fn next_label(&self, cx: &App) -> Option<SharedString> {
        match self.slide {
            Slide::Welcome => Some(tr("Get Started").into()),
            Slide::Languages => Some(
                self.languages
                    .read(cx)
                    .next_label()
                    .unwrap_or_else(|| tr("Continue").into()),
            ),
            Slide::Finish => None,
            _ => Some(tr("Continue").into()),
        }
    }

    /// The dots at the bottom, grouped by chapter, with the chapters' names: the current chapter
    /// bright, the current slide's dot long, the slides passed tinted. A dot shows its slide, a
    /// chapter's name its first slide.
    fn render_dots(&self, ui: UiColors, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.slide.index();
        div()
            .flex()
            .items_center()
            .gap_1()
            .children(Chapter::ALL.into_iter().map(|chapter| {
                let here = self.slide.chapter() == chapter;
                let dots = SLIDES
                    .into_iter()
                    .enumerate()
                    .filter(|(_, slide)| slide.chapter() == chapter)
                    .map(|(index, slide)| {
                        let on = index == current;
                        let rest = if index < current {
                            UiColors::tint(ui.accent, 0.55)
                        } else {
                            UiColors::tint(ui.text_muted, 0.35)
                        };
                        let accent = ui.accent;
                        // A dot's own room is larger than the dot: easy to hit.
                        div()
                            .id(SharedString::from(format!("welcome-dot-{}", slide.id())))
                            .h(px(16.))
                            .flex()
                            .items_center()
                            .px(px(2.))
                            .cursor_pointer()
                            .group("welcome-dot")
                            .child(
                                div()
                                    .h(px(7.))
                                    .rounded(px(4.))
                                    .when(!on, |dot| {
                                        dot.group_hover("welcome-dot", move |style| {
                                            style.bg(UiColors::tint(ui.accent, 0.8))
                                        })
                                    })
                                    // The current slide's dot is long and bright: the next
                                    // one grows as this one shrinks back.
                                    .with_transition(
                                        "welcome-dot-pill",
                                        if on { 1. } else { 0. },
                                        motion::SMOOTH,
                                        move |dot, on| {
                                            dot.w(px(motion::lerp(7., 22., on)))
                                                .bg(motion::mix(rest, accent, on))
                                        },
                                    ),
                            )
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.show(slide, window, cx)
                            }))
                    });
                div()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .id(SharedString::from(format!("welcome-chapter-{chapter:?}")))
                            .ml_2p5()
                            .mr_1()
                            .px_1()
                            .rounded(px(ui::RADIUS_XS))
                            .cursor_pointer()
                            .text_size(px(theme::TEXT_XS + 0.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if here { ui.foreground } else { ui.dim })
                            .hover(move |style| style.text_color(ui.foreground))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.show(chapter.first_slide(), window, cx)
                            }))
                            .child(chapter.title()),
                    )
                    .children(dots)
            }))
    }

    /// The bar of the keys opened as a reference sheet (Help → Keyboard Shortcuts): the whole
    /// guide on the left, Close on the right.
    fn render_reference_bar(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(px(BAR_HEIGHT))
            .px_4()
            .flex()
            .items_center()
            .justify_between()
            .child(
                ghost_button(
                    "welcome-whole-guide",
                    Some(IconName::Logo),
                    tr("Welcome Guide"),
                    ui,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.show(Slide::Welcome, window, cx)
                })),
            )
            .child(
                cta_button("welcome-close", tr("Close"), None, ui).on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| this.close(window, cx)),
                ),
            )
    }

    /// The bar on the frame under the slide: Back, the dots, Skip and the main button.
    fn render_bar(&self, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        if self.reference {
            return self.render_reference_bar(ui, cx).into_any_element();
        }
        let first = self.slide.index() == 0;
        let skip = match self.slide.chapter() {
            Chapter::Setup => Some(tr("Skip Setup")),
            Chapter::Tour => Some(tr("Skip Tour")),
            Chapter::Start => None,
        };
        let back = (!first).then(|| {
            ghost_button("welcome-back", Some(IconName::ArrowLeft), tr("Back"), ui)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.previous(window, cx)))
        });
        let next = self.next_label(cx).map(|label| {
            cta_button("welcome-next", label, Some(IconName::ArrowRight), ui)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.next(window, cx)))
        });
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(px(BAR_HEIGHT))
            .px_4()
            .flex()
            .items_center()
            .child(
                // Both sides take the same room: the dots stay in the middle of the window.
                div().flex_1().flex().items_center().children(back),
            )
            .child(self.render_dots(ui, cx))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .children(skip.map(|label| {
                        ghost_button("welcome-skip", None, label, ui).on_click(
                            cx.listener(|this, _: &ClickEvent, window, cx| this.skip(window, cx)),
                        )
                    }))
                    .children(next),
            )
            .into_any_element()
    }
}

impl Focusable for WelcomeGuide {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for WelcomeGuide {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let style = ui::style(cx);
        let flat = style == crate::base::settings::UiStyle::Flat;
        self.follow_scale(window, cx);
        self.follow_title(window);
        if self.tasks.animating() {
            window.request_animation_frame();
        }
        let content = self.render_slide(self.slide, window, cx);
        let gap = ui::island_gap(style);
        // A window the screen made smaller than the guide scrolls its slide instead of squeezing it.
        let bar = match self.mode {
            Mode::Guide => BAR_HEIGHT,
            Mode::WhatsNew => gap,
        };
        let room = window.viewport_size().height - px(ui::TITLE_BAR_HEIGHT) - px(bar);
        let height = room.max(px(HEIGHT - ui::TITLE_BAR_HEIGHT - bar));
        // A slide comes in from the side it is on, fading in — keyed by the slide, it plays the
        // first frame the slide shows. Painted only: the slide is laid out in its place, and takes
        // the mouse there, from the start.
        let page = div().relative().w_full().h(height).child(content);
        let page = if self.moving {
            let id = SharedString::from(format!("welcome-page-{}", self.slide.id()));
            motion::Appear::slide(motion::SLIDE * self.direction, 0.).apply(id, page)
        } else {
            page.into_any_element()
        };
        // The slide that left fades out where it was, drifting the other way, taking no input.
        if self.leaving.as_ref().is_some_and(motion::Leaving::done) {
            self.leaving = None;
        }
        let left = self
            .leaving
            .as_ref()
            .map(|leaving| (leaving.value, leaving.progress(window)));
        let left = left.map(|(slide, progress)| {
            let content = self.render_slide(slide, window, cx);
            let page = div()
                .id(SharedString::from(format!("welcome-left-{}", slide.id())))
                .absolute()
                .top_0()
                .left_0()
                .w_full()
                .h(height)
                .child(content);
            let shift = -motion::SLIDE * self.direction * progress;
            motion::inert(
                motion::leaving_style(page, progress, (0.5, 0.5))
                    .transform_translate(px(shift), px(0.)),
            )
        });
        let slide = div()
            .id("welcome-slide")
            .size_full()
            .overflow_y_scroll()
            .children(left)
            .child(page);
        let title = self.title();
        let os = title_bar::os();
        let window_buttons = title_bar::render_window_buttons(
            title_bar::window_buttons(os, window.is_fullscreen(), false, false),
            ui,
        );
        div()
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            // ↵, ← → and Esc belong to the guide only while it has the focus itself: typed into
            // something on a slide (the sign-in's terminal), they go on to it.
            .on_action(cx.listener(|this, _: &Next, window, cx| {
                if this.has_keys(window, cx) {
                    this.next(window, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &Previous, window, cx| {
                if this.has_keys(window, cx) {
                    this.previous(window, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &Close, window, cx| {
                if this.has_keys(window, cx) {
                    this.close(window, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &CloseWindow, window, cx| this.close(window, cx)))
            .on_action(cx.listener(|this, action: &TryTask, _, cx| this.try_task(action.0, cx)))
            .size_full()
            .relative()
            .bg(ui.frame)
            .font_family(theme::ui_font())
            .text_size(px(theme::TEXT_MD))
            .text_color(ui.foreground)
            .when(!flat, |root| root.child(ui::frame_glow(ui)))
            .child(
                // On Windows (part 10.9) the title bar is the guide's caption, with minimize and
                // close at its right end: the guide can't be resized.
                title_bar::caption(
                    os,
                    div()
                        .h(px(ui::TITLE_BAR_HEIGHT))
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .text_size(px(theme::TEXT_SM + 0.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ui.text_muted)
                        .child(icon(IconName::Logo, ui.accent_text).size(px(13.)))
                        .child(title),
                )
                .when_some(window_buttons, |bar, buttons| {
                    bar.relative()
                        .child(div().absolute().top_0().right_0().h_full().child(buttons))
                }),
            )
            .child(
                ui::island(ui, style)
                    .absolute()
                    .top(px(ui::TITLE_BAR_HEIGHT))
                    .left(px(gap))
                    .right(px(gap))
                    // What's New draws its own bar inside the island.
                    .bottom(px(match self.mode {
                        Mode::Guide => BAR_HEIGHT,
                        Mode::WhatsNew => gap,
                    }))
                    .overflow_hidden()
                    // Flat: the panel between lines, as the main window's panels are.
                    .when(flat, |island| {
                        island
                            .border_t_1()
                            .border_b_1()
                            .border_color(ui.island_border)
                    })
                    .child(slide),
            )
            .when(self.mode == Mode::Guide, |root| {
                root.child(self.render_bar(ui, cx))
            })
    }
}
