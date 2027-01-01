use gpui::prelude::*;
use gpui::{
    App, Context, FocusHandle, Focusable, Render, ScrollHandle, Window, WindowHandle, div, point,
    px,
};

use crate::base::components as ui;
use crate::base::landscape::LandscapeCards;
use crate::base::notifications::Notification;
use crate::base::params::{by_keys, keyboard};
use crate::base::settings::Settings;
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::settings_look::SchemeCards;
use crate::frame::title_bar;
use crate::i18n::tr;
use crate::welcome::actions::TryTask;
#[cfg(target_os = "macos")]
use crate::welcome::ui::guide::appkit;
use crate::welcome::ui::guide::{
    Close, CloseWindow, Mode, Next, OpenGuide, Previous, SLIDES, Slide, Start, Tour, WelcomeGuide,
    free_room, reduce_motion, window_size, window_title,
};
use crate::welcome::ui::{agents, finish, languages, tour, whats_new};
use crate::workspace::{self, Workspace};

/// The guide's key context: its own keys, the live tasks' keys.
pub const CONTEXT: &str = "WelcomeGuide";

/// The schemes on the Appearance slide: in a row, with pictures of this height.
const SCHEMES: (u16, f32) = (5, 62.);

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
        let agents = cx.new(|cx| agents::AgentStep::new(window, cx));
        let (columns, height) = SCHEMES;
        let schemes = cx.new(|cx| SchemeCards::small(columns, height, window, cx));
        let landscapes = cx.new(LandscapeCards::new);
        // The theme, the look and the language change from this window and others: it redraws.
        let subscriptions = vec![
            cx.observe_global::<Theme>(|_, cx| cx.notify()),
            cx.observe_global::<Settings>(|_, cx| cx.notify()),
            cx.observe(&landscapes, |_, _, cx| cx.notify()),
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
            page: ScrollHandle::new(),
            schemes,
            landscapes,
            languages,
            agents,
            tasks: tour::Tasks::default(),
            finish: finish::Finish::load(cx),
            news: whats_new::News::load(cx),
            first_launch,
            onboarding_recorded: false,
            reference: false,
            left: false,
            sized_for: (start.mode(), window.ui_scale()),
            title: window_title(start).into(),
            _subscriptions: subscriptions,
        };
        guide.go(start, window, cx);
        // The first slide is there with the window.
        guide.moving = false;
        guide
    }

    /// Shows the slide (or What's New) `start` says.
    pub fn go(&mut self, start: Start, window: &mut Window, cx: &mut Context<Self>) {
        match start {
            Start::Slide(slide) => {
                self.mode = Mode::Guide;
                self.reference = false;
                self.show(slide, window, cx);
            }
            Start::WhatsNew => {
                self.mode = Mode::WhatsNew;
                self.news = whats_new::News::load(cx);
                self.moving = false;
                self.page.set_offset(point(px(0.), px(0.)));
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
            self.slide = slide;
            self.page.set_offset(point(px(0.), px(0.)));
            // The mouse may have been over a scheme's card: nothing says it left.
            self.schemes.update(cx, |cards, cx| cards.left(cx));
        }
        if slide == Slide::Finish && self.first_launch && !self.onboarding_recorded {
            self.onboarding_recorded = true;
            flux_base::telemetry::record(flux_base::telemetry::Metric::OnboardingCompleted);
        }
        window.focus(&self.focus_handle);
        // The render asks for the transition's frames (`request_animation_frame` works only while
        // a view draws).
        cx.notify();
    }

    /// Continue: the next slide (the chosen languages start installing on the way); after the last
    /// one the guide closes.
    pub(in crate::welcome::ui::guide) fn next(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.reference {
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

    /// ↵ and →: the main button of what the window shows.
    fn forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match (self.mode, self.slide) {
            (Mode::WhatsNew, _) => whats_new::save(self, window, cx),
            (Mode::Guide, Slide::Finish) => finish::open_folder(window, cx),
            (Mode::Guide, _) => self.next(window, cx),
        }
    }

    pub(in crate::welcome::ui::guide) fn previous(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.mode == Mode::WhatsNew || self.reference {
            return;
        }
        if let Some(index) = self.slide.index().checked_sub(1) {
            self.show(SLIDES[index], window, cx);
        }
    }

    /// Skip: straight to "All set".
    pub(in crate::welcome::ui::guide) fn skip(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.first_launch && !self.onboarding_recorded {
            self.onboarding_recorded = true;
            flux_base::telemetry::record(flux_base::telemetry::Metric::OnboardingSkipped);
        }
        self.show(Slide::Finish, window, cx);
    }

    /// Closes the guide (Esc, ⌘W, "All set"'s buttons, Later in What's New). Alone on the
    /// first launch, it leaves the start screen behind.
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.schemes.update(cx, |cards, cx| cards.left(cx));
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
        if !self.onboarding_recorded {
            self.onboarding_recorded = true;
            flux_base::telemetry::record(flux_base::telemetry::Metric::OnboardingSkipped);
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

    /// The way forward has the keyboard: the focus is on the guide itself, or the mouse chose
    /// something last — not Tab. Otherwise the key goes on to the control that has the focus.
    pub(in crate::welcome::ui) fn leads(&self, window: &Window) -> bool {
        self.focus_handle.is_focused(window) || !by_keys()
    }

    fn has_keys(&self, window: &Window, cx: &mut Context<Self>) -> bool {
        let own = self.leads(window);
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

    /// The window shows something else, or the interface scale changed while it is open: it takes the
    /// new size (within the screen), around the same middle.
    fn follow_size(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (mode, scale) = (self.mode, window.ui_scale());
        if self.sized_for.0 == mode && (scale - self.sized_for.1).abs() < 0.001 {
            return;
        }
        self.sized_for = (mode, scale);
        let display = window.display(cx).map(|display| display.id());
        let size = window_size(mode, scale, free_room(display, cx).size);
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
}

impl Focusable for WelcomeGuide {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for WelcomeGuide {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        // The title first: the window to resize is found by it.
        self.follow_title(window);
        self.follow_size(window, cx);
        let content = match self.mode {
            Mode::Guide => self.render_guide(window, cx),
            Mode::WhatsNew => whats_new::render(self, window, cx),
        };
        keyboard(div(), self.page.clone())
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            // The mouse chooses and leaves the focus where it was: on the way forward. What takes
            // the keyboard for itself (a menu, the sign-in's terminal) asks for it.
            .capture_any_mouse_down(|_, window, _| window.prevent_default())
            // ↵, ← → and Esc belong to the guide while nothing on a slide has them: a control Tab
            // has led to, the sign-in's terminal.
            .on_action(cx.listener(|this, _: &Next, window, cx| {
                if this.has_keys(window, cx) {
                    this.forward(window, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &Previous, window, cx| {
                if this.has_keys(window, cx) {
                    this.previous(window, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &Close, window, cx| this.close(window, cx)))
            .on_action(cx.listener(|this, _: &CloseWindow, window, cx| this.close(window, cx)))
            .on_action(cx.listener(|this, action: &TryTask, _, cx| this.try_task(action.0, cx)))
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(ui.editor)
            .font_family(theme::ui_font())
            .text_size(px(theme::TEXT_MD))
            .text_color(ui.foreground)
            .child(content)
            .children(render_caption(window, ui))
    }
}

/// On Windows (part 10.9) the top of the window is its caption, with minimize and close at the right
/// end: the guide can't be resized. On macOS the system draws the lights over the landscape.
fn render_caption(window: &Window, ui: UiColors) -> Option<impl IntoElement + use<>> {
    let os = title_bar::os();
    let buttons = title_bar::render_window_buttons(
        title_bar::window_buttons(os, window.is_fullscreen(), false, false),
        ui,
    )?;
    Some(
        title_bar::caption(os, div())
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(ui::TITLE_BAR_HEIGHT))
            .flex()
            .justify_end()
            .child(buttons),
    )
}
