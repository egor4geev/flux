use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    App, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, ScrollHandle, SharedString,
    Subscription, Task, Window,
};

use crate::app::updates;
use crate::base::components as ui;
use crate::base::input::{InputEvent, TextInput};
use crate::base::params::{self, Query};
use crate::base::region_guard;
use crate::base::settings;
use crate::frame::model::settings_view::Section;
use crate::frame::ui::membership::MembershipCard;
use crate::frame::ui::settings_view::{Handles, SettingsView, server_rows};
use crate::i18n::tr;

/// Agents → Country Check: "checked 5 s ago" counts on this often while the page shows.
const CLOCK_TICK: Duration = Duration::from_secs(1);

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
        target: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let servers = server_rows(&handles.plugins, cx);
        let search = cx.new(|cx| TextInput::new(tr("Search settings"), cx).borderless());
        // A plugin turned off takes its page with it.
        let mut subscriptions = vec![
            cx.subscribe(&search, |this, _, _: &InputEvent, cx| this.searched(cx)),
            cx.observe(&handles.plugins, |this, _, cx| {
                if this.page(&this.section, cx).is_none() {
                    this.section = Section::Plugins;
                }
                cx.notify()
            }),
            cx.observe(&handles.claude, |_, _, cx| cx.notify()),
            // Language plugins turned on or off, installed, removed: other servers.
            cx.observe_global::<crate::base::contributions::Contributions>(|this, cx| {
                this.servers_changed(cx)
            }),
            // A parameter changed, here or in the file; a server turned off or given its own command.
            cx.observe_global::<settings::Settings>(|this, cx| {
                if settings::lsp(cx) != this.user_servers {
                    this.servers_changed(cx)
                }
                if this.section == Section::System {
                    this.refresh_telemetry_status(cx);
                }
                cx.notify();
            }),
        ];
        subscriptions.extend(Self::redraws(cx));
        let mut view = Self {
            focus_handle: cx.focus_handle(),
            section: section.clone(),
            nav_focus: cx.focus_handle().tab_index(0).tab_stop(true),
            nav_scroll: ScrollHandle::new(),
            reveal: true,
            search,
            search_focused: true,
            query: Query::default(),
            chosen: 0,
            follow_chosen: Rc::default(),
            only_changed: false,
            scrolls: HashMap::new(),
            list_scroll: ScrollHandle::new(),
            shown: false,
            store: handles.lsp,
            plugins: handles.plugins,
            workspace: handles.workspace,
            target: target.clone(),
            views: HashMap::new(),
            servers,
            jobs: HashMap::new(),
            user_servers: settings::lsp(cx),
            claude: handles.claude,
            custom_proxy_for: None,
            about_copied: ui::Copied::default(),
            membership: cx.new(|cx| MembershipCard::new(window, cx)),
            telemetry_copied: ui::Copied::default(),
            telemetry_status: None,
            #[cfg(feature = "scenario")]
            telemetry_modal_opened: false,
            checks: Default::default(),
            crashes: None,
            _tasks: Vec::new(),
            _clock: Self::clock(cx),
            _subscriptions: subscriptions,
        };
        view.check_pages(cx);
        view.refresh(cx);
        view.select(section, window, cx);
        if let Some(target) = target {
            let scroll = view.page_scroll(&view.section.clone());
            params::lead_to(target, &scroll, window, cx);
        }
        // The window takes the focus when it opens; the search is where it goes from there.
        let search = view.search.focus_handle(cx);
        window.defer(cx, move |window, _| window.focus(&search));
        view
    }

    /// What the pages and the sidebar show changed elsewhere: a new version of Flux, a check of the
    /// country, a site allowed on a board.
    fn redraws(cx: &mut Context<Self>) -> impl Iterator<Item = Subscription> + use<> {
        let updates =
            updates::updates(cx).map(|updates| cx.observe(&updates, |_, _, cx| cx.notify()));
        let guard =
            region_guard::global(cx).map(|guard| cx.observe(&guard, |_, _, cx| cx.notify()));
        let sites = cx.observe_global::<flux_board::SharedSites>(|_, cx| cx.notify());
        updates.into_iter().chain(guard).chain([sites])
    }

    /// An answer that only refreshes the time doesn't notify: the clock redraws the page.
    fn clock(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(CLOCK_TICK).await;
                let alive = this.update(cx, |this, cx| {
                    if matches!(this.section, Section::Agents | Section::Agent(_))
                        && region_guard::verdict(cx).checked_at().is_some()
                    {
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        })
    }
}
