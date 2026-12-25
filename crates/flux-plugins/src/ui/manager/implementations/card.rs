//! The card of an installed plugin: who it is, its buttons, why it doesn't run, the tabs.

use flux_plugin::registry::PluginSource;
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, Window, div, px};

use crate::PluginStatus;
use crate::api::PluginManagerEvent;
use crate::base::components::{self as ui, NoticeKind};
use crate::base::params::link;
use crate::base::theme::Theme;
use crate::catalog;
use crate::i18n::{tr, trf};
use crate::model::manager::{Shown, Tab, is_essential, unavailable_reason};
use crate::ui::catalog::progress_line;
use crate::ui::manager::parts::{self, BIG_FACE};
use crate::ui::manager::{PluginManager, plugin_face};

impl PluginManager {
    pub(super) fn card(
        &mut self,
        plugin: &Shown,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let ui = Theme::ui(cx);
        let manifest = plugin.manifest();
        let mut facts = parts::origin(
            &manifest.version,
            &manifest.authors,
            manifest.repository.as_deref(),
            ui,
        );
        // Where it comes from; a downloaded plugin needs no word.
        let source = match plugin.entry.source {
            PluginSource::Bundled if is_essential(&plugin.id) => Some((tr("Part of Flux"), None)),
            PluginSource::Bundled => Some((tr("Built-in"), None)),
            PluginSource::Installed => None,
            PluginSource::Dev => Some((tr("Under development"), Some(ui.amber))),
        };
        facts.extend(source.map(|(label, color)| {
            div()
                .when_some(color, |label, color| label.text_color(color))
                .child(label)
                .into_any_element()
        }));
        let page = cx.entity().downgrade();
        let back = parts::way_back(window, ui, {
            let page = page.clone();
            move |_, cx| {
                page.update(cx, |this, cx| {
                    this.opened = false;
                    cx.notify();
                })
                .ok();
            }
        });
        let labels = Tab::ALL.map(|tab| (tab.label(), tab == self.tab));
        let tabs = parts::tabs(labels, ui, move |index, _, cx| {
            page.update(cx, |this, cx| this.set_tab(Tab::ALL[index], cx))
                .ok();
        });
        let head = parts::head(plugin_face(plugin, BIG_FACE, cx), plugin.name(), facts, ui);
        let mut card: Vec<AnyElement> = Vec::new();
        card.extend(back.map(IntoElement::into_any_element));
        card.push(head.into_any_element());
        card.push(self.buttons(plugin, cx).into_any_element());
        card.extend(self.trouble(plugin, cx).map(IntoElement::into_any_element));
        card.push(tabs.into_any_element());
        card.push(self.tab(plugin, cx));
        card
    }

    /// The plugin's buttons: update, on / off, restart, reload, settings, uninstall.
    fn buttons(&self, plugin: &Shown, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let on = plugin.on();
        let row = div()
            .flex_none()
            .mt(px(15.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(7.));
        if let Some(progress) = catalog::progress(&plugin.id, cx) {
            return row.child(progress_line(&plugin.id, &progress, ui));
        }
        // The catalog's newer version: Update first, as JetBrains IDEs put it.
        let update = self.update_of(&plugin.id, cx).map(|update| {
            let label = trf("Update to {0}", &[&update.version]);
            ui::primary_button("plugin-update", label, true, ui).on_click(cx.listener(
                move |this, _, window, cx| {
                    catalog::install(update.clone(), this.plugins.downgrade(), window, cx)
                },
            ))
        });
        let switch = (plugin.available() && !is_essential(&plugin.id)).then(|| {
            let id = plugin.id.clone();
            let button = if on || update.is_some() {
                let label = if on { tr("Disable") } else { tr("Enable") };
                ui::text_button("plugin-switch", label, false, ui)
            } else {
                ui::primary_button("plugin-switch", tr("Enable"), true, ui)
            };
            button.on_click(cx.listener(move |this, _, _, cx| this.set_enabled(&id, !on, cx)))
        });
        row.children(update)
            .children(switch)
            .children(self.restart_button(plugin, cx))
            .when(on && plugin.manifest().has_settings_page(), |row| {
                let id = plugin.id.clone();
                row.child(
                    ui::text_button("plugin-settings", tr("Settings"), false, ui).on_click(
                        cx.listener(move |_, _, _, cx| {
                            cx.emit(PluginManagerEvent::OpenSettings(id.clone()))
                        }),
                    ),
                )
            })
            .children(self.reload_button(plugin, cx))
            .when(plugin.entry.source != PluginSource::Bundled, |row| {
                let shown = plugin.clone();
                row.child(div().flex_1()).child(
                    ui::text_button("plugin-uninstall", tr("Uninstall"), true, ui).on_click(
                        cx.listener(move |this, _, window, cx| this.uninstall(&shown, window, cx)),
                    ),
                )
            })
    }

    fn restart_button(&self, plugin: &Shown, cx: &mut Context<Self>) -> Option<AnyElement> {
        let id = plugin.id.clone();
        matches!(plugin.status, PluginStatus::Stopped { .. }).then(|| {
            ui::text_button("plugin-restart", tr("Restart"), false, Theme::ui(cx))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.plugins.update(cx, |store, cx| store.restart(&id, cx))
                }))
                .into_any_element()
        })
    }

    fn reload_button(&self, plugin: &Shown, cx: &mut Context<Self>) -> Option<AnyElement> {
        let id = plugin.id.clone();
        (plugin.entry.source == PluginSource::Dev && plugin.on()).then(|| {
            ui::text_button("plugin-reload", tr("Reload"), false, Theme::ui(cx))
                .tooltip(ui::tooltip(
                    tr("Builds the plugin with cargo and loads it again"),
                    None,
                ))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.plugins.update(cx, |store, cx| store.reload(&id, cx))
                }))
                .into_any_element()
        })
    }

    /// Why the plugin isn't running, when it's not: stopped by itself, or unavailable.
    fn trouble(&self, plugin: &Shown, cx: &mut Context<Self>) -> Option<Div> {
        let ui = Theme::ui(cx);
        let notice = match &plugin.status {
            PluginStatus::Stopped { error, details } => {
                let shown = plugin.clone();
                let more = (!details.is_empty()).then(|| {
                    link("plugin-stop-details", tr("Details"), ui).on_click(cx.listener(
                        move |this, _, window, cx| this.show_stop_details(&shown, window, cx),
                    ))
                });
                ui::notice(NoticeKind::Error, trf("Stopped: {0}", &[error]), ui).children(more)
            }
            PluginStatus::Unavailable(reason) => ui::notice(
                NoticeKind::Warning,
                unavailable_reason(&plugin.entry, reason),
                ui,
            ),
            _ => return None,
        };
        Some(div().flex_none().mt(px(13.)).child(notice))
    }
}
