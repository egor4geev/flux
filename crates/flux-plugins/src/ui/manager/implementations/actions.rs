//! What the page does with the plugins: installing from disk, reloading, removing; its menu.

use flux_plugin::registry::PluginSource;
use gpui::prelude::*;
use gpui::{Context, DismissEvent, Entity, Focusable as _, Pixels, Point, Window};

use crate::PluginStatus;
use crate::base::context_menu::ContextMenu;
use crate::base::dialog::Dialog;
use crate::i18n::{tr, trf};
use crate::model::manager::{Shown, dev_ids};
use crate::ui::manager::{OpenMenu, PluginManager, run_install};

impl PluginManager {
    /// «Install Plugin from Disk…» of the gear menu (or the palette while the page has the
    /// focus): the installed plugin gets selected here.
    pub(super) fn install(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        run_install(self.plugins.downgrade(), Some(cx.weak_entity()), window, cx);
    }

    /// «Reload Development Plugins»: every plugin under development is rebuilt and reloaded.
    pub(super) fn reload_dev(&mut self, cx: &mut Context<Self>) {
        let dev = dev_ids(self.shown(cx));
        self.plugins.update(cx, |store, cx| {
            for id in &dev {
                store.reload(id, cx);
            }
        });
    }

    /// Asks, then removes an installed plugin or unlinks one under development.
    pub(super) fn uninstall(
        &mut self,
        plugin: &Shown,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = plugin.name();
        let message = match plugin.entry.source {
            PluginSource::Dev => {
                tr("Flux stops using the plugin's folder; the folder itself stays on disk.")
            }
            _ => tr("The plugin is deleted; its data and settings stay, in case it comes back."),
        };
        let answer = Dialog::warning(trf("Uninstall “{0}”?", &[&name]))
            .message(message)
            .danger(tr("Uninstall"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        let id = plugin.id.clone();
        let plugins = self.plugins.clone();
        cx.spawn_in(window, async move |_, cx| {
            if answer.await != Some(0) {
                return;
            }
            let result = plugins.update(cx, |store, cx| store.uninstall(&id, cx));
            if let Ok(Err(reason)) = result {
                Dialog::warning(trf("Couldn't uninstall “{0}”", &[&name]))
                    .message(reason)
                    .primary(tr("OK"))
                    .show_async(cx)
                    .await;
            }
        })
        .detach();
    }

    /// What stopped the plugin, in full: the error and its details (the backtrace, the build
    /// output).
    pub(super) fn show_stop_details(
        &mut self,
        plugin: &Shown,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let PluginStatus::Stopped { error, details } = &plugin.status else {
            return;
        };
        let mut dialog = Dialog::warning(trf("“{0}” stopped", &[&plugin.name()]))
            .message(error.clone())
            .primary(tr("OK"));
        if !details.is_empty() {
            dialog = dialog.folded_details(details.clone());
        }
        // The answer doesn't matter: the dialog only tells.
        drop(dialog.show(window, cx));
    }

    pub(super) fn open_menu(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The items' actions are dispatched where the focus was: here, so the page handles them.
        window.focus(&self.focus_handle);
        let has_dev = self
            .shown(cx)
            .iter()
            .any(|plugin| plugin.entry.source == PluginSource::Dev);
        let menu = cx.new(|cx| {
            ContextMenu::new(window, cx)
                .entry(tr("Install Plugin from Disk…"), crate::InstallFromDisk)
                .entry(tr("Check for Updates"), crate::actions::CheckForUpdates)
                .separator()
                .entry_if(
                    has_dev,
                    tr("Reload Development Plugins"),
                    crate::ReloadDevPlugins,
                )
        });
        let focus = menu.focus_handle(cx);
        let subscriptions = [
            cx.subscribe_in(&menu, window, |this, menu, _: &DismissEvent, window, cx| {
                this.close_menu(menu, window, cx)
            }),
            cx.on_focus_out(&focus, window, {
                let menu = menu.clone();
                move |this, _, window, cx| this.close_menu(&menu, window, cx)
            }),
        ];
        window.focus(&focus);
        self.menu = Some(OpenMenu {
            menu,
            position,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    pub(super) fn close_menu(
        &mut self,
        menu: &Entity<ContextMenu>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.menu.as_ref().is_none_or(|open| open.menu != *menu) {
            return;
        }
        let had_focus = menu.focus_handle(cx).contains_focused(window, cx);
        self.menu = None;
        if had_focus {
            window.focus(&self.focus_handle);
        }
        cx.notify();
    }
}
