use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    App, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, FontWeight, Render,
    ScrollHandle, SharedString, Window, div, px,
};

use crate::app::memory_settings::{MemorySettingsPage, ShowMemoryReport};
use crate::app::update_settings::UpdatesSettingsPage;
use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::input::{InputEvent, TextInput};
use crate::base::motion;
use crate::base::region_guard;
use crate::base::settings;
use crate::base::theme::{self, Theme};
use crate::editor::settings::EditorSettingsPage;
use crate::frame::appearance_settings::{AppearancePage, Page};
use crate::frame::model::settings_view::Section;
use crate::frame::ui::settings_view::{About, Dismiss, Handles, SettingsView, server_rows};
use crate::i18n::tr;
use crate::plugins::settings::PluginSettingsPage;

/// The window's size; a small Flux window gets a smaller one, with a margin around it. The height
/// fits the sidebar's 20 rows; more scroll.
const WIDTH: f32 = 880.;

const HEIGHT: f32 = 700.;

/// The margin between Settings and the sides of a small window (the height — `ui::dialog_height`).
const WINDOW_MARGIN: f32 = 16.;

/// A page coming in rises from this far below as it fades in.
const PAGE_RISE: f32 = 8.;

/// Agents → Country Check: "checked 5 s ago" counts on this often while the page shows.
const CLOCK_TICK: Duration = Duration::from_secs(1);

/// An agent's proxy address is saved this long after the typing stops: each saved address is a
/// route with its own country check, and a half-typed one fails it (and stops the agent).
const PROXY_COMMIT_DELAY: Duration = Duration::from_millis(1500);

impl EventEmitter<DismissEvent> for SettingsView {}

impl Focusable for SettingsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl SettingsView {
    pub(in crate::frame::ui::settings_view) fn new(
        handles: Handles,
        section: Section,
        plugin: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let servers = server_rows(&handles.plugins, cx);
        let claude_args = cx.new(|cx| {
            let mut input = TextInput::new("--add-dir ../shared", cx).code();
            input.set_text(&settings::claude(cx).extra_args.join(" "), cx);
            input
        });
        let countries = cx.new(|cx| {
            let mut input = TextInput::new("RU, BY", cx);
            input.set_text(&settings::claude(cx).blocked_countries.join(", "), cx);
            input
        });
        let agent_proxy = cx.new(|cx| TextInput::new("http://127.0.0.1:7890", cx).code());
        // A plugin turned off takes its page with it.
        let mut subscriptions = vec![
            cx.observe(&handles.plugins, |this, _, cx| {
                if let Section::Plugin(id) = &this.section
                    && !this.plugin_pages_listed(cx).contains(id)
                {
                    this.section = Section::Plugins;
                }
                cx.notify()
            }),
            cx.observe(&handles.claude, |_, _, cx| cx.notify()),
            // Language plugins turned on or off, installed, removed: other servers.
            cx.observe_global::<crate::base::contributions::Contributions>(|this, cx| {
                this.servers_changed(cx)
            }),
            // A server turned off or given its own command (`settings.json`, the switches).
            cx.observe_global::<settings::Settings>(|this, cx| {
                if settings::lsp(cx) != this.user_servers {
                    this.servers_changed(cx)
                }
            }),
            cx.subscribe(&claude_args, |this, input, _: &InputEvent, cx| {
                let Some(agent_id) = this.selected_agent.clone() else {
                    return;
                };
                let args = input.read(cx).text();
                let args: Vec<String> = args.split_whitespace().map(str::to_string).collect();
                settings::update_agent_config(&agent_id, cx, |cfg| cfg.extra_args = args);
                this.claude.update(cx, |_, cx| cx.notify());
            }),
            // A typo doesn't change the list: it stays as it was until every word is a code (a
            // half-typed code would unblock a country for a moment).
            cx.subscribe(&countries, |this, input, _: &InputEvent, cx| {
                let Some(agent_id) = this.selected_agent.clone() else {
                    return;
                };
                let text = input.read(cx).text();
                if flux_agent::region::invalid_codes(&text).is_empty() {
                    let codes = flux_agent::region::parse_codes(&text);
                    if codes != settings::agent_config(&agent_id, cx).blocked_countries {
                        settings::update_agent_config(&agent_id, cx, |cfg| {
                            cfg.blocked_countries = codes
                        });
                    }
                }
                cx.notify();
            }),
            cx.subscribe(&agent_proxy, |this, _, _: &InputEvent, cx| {
                this.proxy_commit = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(PROXY_COMMIT_DELAY).await;
                    this.update(cx, |this, cx| this.commit_agent_proxy(cx)).ok();
                }));
                cx.notify();
            }),
        ];
        if let Some(guard) = region_guard::global(cx) {
            subscriptions.push(cx.observe(&guard, |_, _, cx| cx.notify()));
        }
        // An answer that only refreshes the time doesn't notify: the clock redraws the page.
        let clock = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(CLOCK_TICK).await;
                let alive = this.update(cx, |this, cx| {
                    if this.section == Section::Agents
                        && region_guard::verdict(cx).checked_at().is_some()
                    {
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        });
        let mut view = Self {
            focus_handle: cx.focus_handle(),
            section: Section::Theme,
            sidebar_scroll: ScrollHandle::new(),
            reveal: None,
            store: handles.lsp,
            plugins: handles.plugins,
            workspace: handles.workspace,
            manager: None,
            initial_plugin: plugin,
            plugin_pages: HashMap::new(),
            appearance: None,
            editor: None,
            updates: None,
            memory: None,
            servers,
            jobs: HashMap::new(),
            user_servers: settings::lsp(cx),
            claude: handles.claude,
            selected_agent: None,
            claude_args,
            countries,
            agent_proxy,
            custom_proxy_for: None,
            proxy_commit: None,
            about_copied: ui::Copied::default(),
            display_choices: RefCell::default(),
            _tasks: Vec::new(),
            _clock: clock,
            _subscriptions: subscriptions,
        };
        view.refresh(cx);
        view.select(section, window, cx);
        view
    }

    /// Shows a section; the Plugins page and the plugins' pages are made when first shown. The
    /// Plugins page puts the focus into its search field, as JetBrains IDEs do.
    pub(super) fn select(&mut self, section: Section, window: &mut Window, cx: &mut Context<Self>) {
        // The plugin's page left: its blocks are out of sight (API 0.5).
        if let Section::Plugin(id) = &self.section
            && section != self.section
            && let Some(page) = self.plugin_pages.get(id)
        {
            page.update(cx, |page, cx| page.set_in_sight(false, cx));
        }
        if section == Section::Agents {
            self.selected_agent = None;
        }
        // The memory report refreshes only while it shows.
        if section != Section::Memory
            && let Some(page) = &self.memory
        {
            page.update(cx, |page, cx| page.set_shown(false, cx));
        }
        match &section {
            Section::Plugins => {
                let manager = self.manager(window, cx);
                if let Some(id) = self.initial_plugin.take() {
                    manager.update(cx, |manager, cx| manager.reveal(id, cx));
                }
                // The window's modal layer focuses Settings once they are made: the search takes
                // the focus after that.
                let manager = manager.downgrade();
                window.defer(cx, move |window, cx| {
                    manager
                        .update(cx, |manager, cx| manager.focus_search(window, cx))
                        .ok();
                });
            }
            Section::Plugin(id) => {
                if !self.plugin_pages.contains_key(id) {
                    let plugins = self.plugins.clone();
                    let id = id.clone();
                    let page =
                        cx.new(|cx| PluginSettingsPage::new(id.clone(), plugins, window, cx));
                    self.plugin_pages.insert(id, page);
                }
                if let Some(page) = self.plugin_pages.get(id) {
                    page.update(cx, |page, cx| page.set_in_sight(true, cx));
                }
                window.focus(&self.focus_handle);
            }
            Section::Theme | Section::Interface | Section::FileIcons | Section::Language => {
                let page = section.appearance_page().unwrap_or(Page::Theme);
                match &self.appearance {
                    Some(appearance) => {
                        appearance.update(cx, |appearance, cx| appearance.show(page, cx))
                    }
                    None => {
                        let appearance = cx.new(|cx| AppearancePage::new(page, window, cx));
                        self.appearance = Some(appearance);
                    }
                }
                if !self.focus_handle.is_focused(window) {
                    window.focus(&self.focus_handle);
                }
            }
            Section::Editor => {
                if self.editor.is_none() {
                    self.editor = Some(cx.new(|cx| EditorSettingsPage::new(window, cx)));
                }
                if !self.focus_handle.is_focused(window) {
                    window.focus(&self.focus_handle);
                }
            }
            Section::Updates => {
                if self.updates.is_none() {
                    self.updates = Some(cx.new(|cx| UpdatesSettingsPage::new(window, cx)));
                }
                if !self.focus_handle.is_focused(window) {
                    window.focus(&self.focus_handle);
                }
            }
            Section::Memory => {
                let page = self
                    .memory
                    .get_or_insert_with(|| cx.new(|cx| MemorySettingsPage::new(window, cx)))
                    .clone();
                page.update(cx, |page, cx| page.set_shown(true, cx));
                if !self.focus_handle.is_focused(window) {
                    window.focus(&self.focus_handle);
                }
            }
            _ => {
                // The focus leaves a field of the page that goes away (Esc must still close).
                if !self.focus_handle.is_focused(window) {
                    window.focus(&self.focus_handle);
                }
            }
        }
        self.section = section;
        // The row comes into view (About from the menu, a plugin's page from the Plugins page).
        self.reveal = self.sidebar_row(cx);
        cx.notify();
    }

    /// Settings closed: the plugin's page shown, its blocks are out of sight (API 0.5).
    pub(crate) fn closed(&mut self, cx: &mut Context<Self>) {
        if let Section::Plugin(id) = &self.section
            && let Some(page) = self.plugin_pages.get(id)
        {
            page.update(cx, |page, cx| page.set_in_sight(false, cx));
        }
        if let Some(page) = &self.memory {
            page.update(cx, |page, cx| page.set_shown(false, cx));
        }
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        // The row asked for comes into view once the sidebar is laid out (the next frame, when
        // Settings have just opened); the selection's backdrop is the sidebar's first child.
        if let Some(row) = self.reveal {
            if self.sidebar_scroll.bounds().size.height > px(0.) {
                self.reveal = None;
                self.sidebar_scroll.scroll_to_item(1 + row);
            } else {
                window.request_animation_frame();
            }
        }
        // The Plugins page scrolls its list and its details apart: it takes the whole height.
        let content = match self.section.clone() {
            Section::Theme | Section::Interface | Section::FileIcons | Section::Language => {
                Some(match &self.appearance {
                    Some(page) => page.clone().into_any_element(),
                    None => div().into_any_element(),
                })
            }
            Section::System => Some(self.render_system(cx).into_any_element()),
            Section::Editor => Some(match &self.editor {
                Some(page) => page.clone().into_any_element(),
                None => div().into_any_element(),
            }),
            Section::Updates => Some(match &self.updates {
                Some(page) => page.clone().into_any_element(),
                None => div().into_any_element(),
            }),
            Section::LanguageServers => Some(self.render_language_servers(cx).into_any_element()),
            Section::VersionControl => Some(self.render_version_control(cx).into_any_element()),
            Section::Notifications => Some(self.render_notifications(cx).into_any_element()),
            Section::Agents => Some(self.render_claude(cx).into_any_element()),
            Section::Plugins => None,
            Section::Plugin(id) => Some(match self.plugin_pages.get(&id) {
                Some(page) => page.clone().into_any_element(),
                None => div().into_any_element(),
            }),
            Section::About => Some(self.render_about(cx).into_any_element()),
            Section::Memory => Some(match &self.memory {
                Some(page) => page.clone().into_any_element(),
                None => div().into_any_element(),
            }),
        };
        // A page coming in fades in rising a little, once: keyed by the section, so the page shown
        // doesn't play it again when it redraws.
        let appear = motion::Appear::slide(0., PAGE_RISE).curve(motion::POP);
        let page = SharedString::from(format!("settings-page-{}", self.section.key()));
        let content = match content {
            // Each section scrolls on its own: a page comes in at its top, not where the last
            // one was scrolled to.
            Some(content) => div()
                .id(SharedString::from(format!(
                    "settings-content-{}",
                    self.section.key()
                )))
                .flex_1()
                .min_w_0()
                .overflow_y_scroll()
                .p_4()
                .child(appear.apply(page, div().child(content)))
                .into_any_element(),
            None => appear.apply(
                page,
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .children(self.manager.clone()),
            ),
        };
        let viewport = window.viewport_size();
        let width = WIDTH.min(f32::from(viewport.width) - 2. * WINDOW_MARGIN);
        let height = ui::dialog_height(HEIGHT, window);
        ui::popover(ui)
            .key_context("Settings")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .on_action(
                cx.listener(|this, _: &About, window, cx| this.select(Section::About, window, cx)),
            )
            .on_action(cx.listener(|this, _: &ShowMemoryReport, window, cx| {
                this.select(Section::Memory, window, cx)
            }))
            .w(px(width))
            .h(px(height))
            .flex()
            .flex_col()
            .text_size(px(theme::TEXT_MD))
            .child(
                div()
                    .flex_none()
                    .h(px(44.))
                    .px_4()
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(ui.divider)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(icon(IconName::Settings, ui.text_muted).size(px(15.)))
                            .child(tr("Settings")),
                    )
                    .child(
                        ui::icon_button("settings-close", IconName::Close, ui)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(self.render_sidebar(cx))
                    .child(content),
            )
    }
}
