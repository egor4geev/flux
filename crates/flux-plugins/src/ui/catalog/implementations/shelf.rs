//! The catalog: its categories, the list, the card of the chosen plugin.

use flux_plugin::catalog::{Category, IndexEntry};
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, Window, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::params::link;
use crate::base::theme::{Theme, UiColors};
use crate::i18n::{lang_code, tr, trf};
use crate::manager;
use crate::model::catalog::{Offer, Tab, category_label, error, is_loading, offer, peek, progress};
use crate::ui::catalog::{PluginCatalog, broken_manifest, entry_face, note, progress_line};
use crate::ui::manager::parts::{self, BIG_FACE, FACE};

impl PluginCatalog {
    /// The list of the published plugins and the selected one.
    pub(super) fn shelf(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let listed = self.listed(cx);
        let selected = self
            .selected
            .as_ref()
            .and_then(|id| listed.iter().find(|entry| entry.id == id.as_ref()))
            .cloned();
        let opened = self.opened && selected.is_some();
        let rows = self.rows(&listed, cx);
        let card = match selected {
            Some(entry) => self.card(&entry, window, cx),
            None if peek(cx).is_none() => vec![div().into_any_element()],
            None => vec![parts::empty(
                IconName::Puzzle,
                tr("Select a plugin to see its details"),
                "",
                None,
                ui,
            )],
        };
        let search = div()
            .w_full()
            .flex_none()
            .px(px(10.))
            .pt(px(10.))
            .pb(px(6.))
            .child(self.search.clone());
        let categories = self.categories(cx);
        parts::work(
            |list| list.child(search).child(categories).child(rows),
            |place| place.children(card),
            opened,
            window,
            ui,
        )
    }

    fn categories(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let categories = std::iter::once(None).chain(Category::ALL.into_iter().map(Some));
        let parts = categories.enumerate().map(|(index, category)| {
            let active = self.category == category;
            div()
                .id(("catalog-category", index))
                .flex_none()
                .px(px(5.5))
                .py(px(3.))
                .rounded(px(ui::RADIUS_SM))
                .text_size(px(11.))
                .cursor_pointer()
                .when(active, |part| part.bg(ui.pressed))
                .when(!active, |part| {
                    part.text_color(ui.text_muted)
                        .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
                })
                .on_click(cx.listener(move |this, _, _, cx| this.set_category(category, cx)))
                .child(category_label(category))
        });
        div()
            .w_full()
            .flex_none()
            .flex()
            .flex_wrap()
            .gap(px(1.))
            .px(px(8.))
            .pb(px(6.))
            .children(parts)
    }

    fn rows(&self, listed: &[IndexEntry], cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        if !listed.is_empty() {
            let offers: Vec<Offer> = {
                let store = self.plugins.read(cx);
                listed.iter().map(|entry| offer(entry, store)).collect()
            };
            let rows = listed
                .iter()
                .zip(offers)
                .map(|(entry, offer)| self.row(entry, offer, cx))
                .collect();
            return parts::rows("catalog-list", rows);
        }
        match (peek(cx), error(cx)) {
            (Some(index), _) if index.plugins.is_empty() => {
                parts::empty(IconName::Puzzle, tr("The catalog is empty"), "", None, ui)
            }
            (Some(_), _) => parts::empty(
                IconName::Puzzle,
                tr("Nothing found"),
                tr("Try another word or another category."),
                None,
                ui,
            ),
            (None, Some(error)) => {
                let retry = ui::text_button("catalog-retry", tr("Retry"), false, ui)
                    .on_click(cx.listener(|this, _, _, cx| this.retry(cx)));
                parts::empty(
                    IconName::Warning,
                    tr("Couldn't load the catalog"),
                    error,
                    Some(retry.into_any_element()),
                    ui,
                )
            }
            (None, None) if is_loading(cx) => {
                parts::empty(IconName::Puzzle, tr("Loading the catalog…"), "", None, ui)
            }
            (None, None) => parts::empty(
                IconName::Puzzle,
                tr("The catalog isn't loaded"),
                tr("Flux reads it from the catalog's repository on GitHub."),
                None,
                ui,
            ),
        }
    }

    /// A plugin in the list: its icon, its name, what it is, and what the catalog offers.
    fn row(&self, entry: &IndexEntry, offer: Offer, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let language = lang_code();
        let said = |text: &str| parts::state(text.to_string(), None, ui.text_muted);
        let under = match &offer {
            Offer::Incompatible => parts::state(tr("Needs a newer Flux"), None, ui.warning),
            Offer::Development => parts::state(tr("Under development"), None, ui.amber),
            _ => said(entry.translate(language, &entry.description)),
        };
        let get = |label: &'static str, cx: &mut Context<Self>| {
            let taken = entry.clone();
            link(
                gpui::SharedString::from(format!("catalog-get-{}", entry.id)),
                label,
                ui,
            )
            .text_size(px(12.))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.install(taken.clone(), window, cx)
            }))
            .into_any_element()
        };
        let side = match (progress(&entry.id, cx), &offer) {
            (Some(progress), _) => Some(
                div()
                    .flex_none()
                    .text_size(px(11.5))
                    .text_color(ui.accent_text)
                    .child(progress.label())
                    .into_any_element(),
            ),
            (None, Offer::Install) => Some(get(tr("Install"), cx)),
            (None, Offer::Update { .. }) => Some(get(tr("Update"), cx)),
            (None, Offer::Installed { version }) => Some(
                div()
                    .id(gpui::SharedString::from(format!(
                        "catalog-has-{}",
                        entry.id
                    )))
                    .flex_none()
                    .tooltip(ui::tooltip(trf("Installed: {0}", &[version]), None))
                    .child(icon(IconName::Check, ui.success).size(px(15.)))
                    .into_any_element(),
            ),
            (None, Offer::Development | Offer::Incompatible) => None,
        };
        let id = gpui::SharedString::from(entry.id.clone());
        parts::row(
            format!("catalog-row-{}", entry.id),
            self.selected.as_ref() == Some(&id),
            entry_face(entry, FACE, cx),
            entry.translate(language, &entry.name).to_string(),
            under,
            side,
            ui,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.select(id.clone(), cx);
            this.opened = true;
            cx.notify();
        }))
        .into_any_element()
    }

    /// The selected plugin: who it is, Install / Update, the tabs.
    fn card(&self, entry: &IndexEntry, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let ui = Theme::ui(cx);
        let facts = parts::origin(
            &entry.version,
            &entry.authors,
            entry.repository.as_deref(),
            ui,
        );
        let view = cx.entity().downgrade();
        let back = parts::way_back(window, ui, {
            let view = view.clone();
            move |_, cx| {
                view.update(cx, |this, cx| {
                    this.opened = false;
                    cx.notify();
                })
                .ok();
            }
        });
        let labels = Tab::ALL.map(|tab| (tab.label(), tab == self.tab));
        let tabs = parts::tabs(labels, ui, move |index, _, cx| {
            view.update(cx, |this, cx| {
                this.tab = Tab::ALL[index];
                cx.notify();
            })
            .ok();
        });
        let head = parts::head(
            entry_face(entry, BIG_FACE, cx),
            entry.translate(lang_code(), &entry.name).to_string(),
            facts,
            ui,
        );
        let offer = offer(entry, self.plugins.read(cx));
        let body = match self.tab {
            Tab::Overview => self.overview(entry, cx),
            Tab::Permissions => match entry.parse_manifest() {
                Ok(manifest) => manager::permissions_view(&manifest, ui),
                Err(_) => broken_manifest(ui),
            },
            Tab::Contributions => contributions(entry, ui, cx),
        };
        let key = format!("catalog-tab-{}-{:?}", entry.id, self.tab);
        let mut card: Vec<AnyElement> = Vec::new();
        card.extend(back.map(IntoElement::into_any_element));
        card.push(head.into_any_element());
        card.push(self.buttons(entry, &offer, cx).into_any_element());
        card.push(tabs.into_any_element());
        card.push(parts::tab_body(key, body).into_any_element());
        card
    }

    fn buttons(&self, entry: &IndexEntry, offer: &Offer, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let row = div()
            .flex_none()
            .mt(px(15.))
            .min_h(px(28.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(9.));
        if let Some(progress) = progress(&entry.id, cx) {
            return row.child(progress_line(&entry.id, &progress, ui));
        }
        let get = |label: String, cx: &mut Context<Self>| {
            let taken = entry.clone();
            ui::primary_button("catalog-install", label, true, ui).on_click(
                cx.listener(move |this, _, window, cx| this.install(taken.clone(), window, cx)),
            )
        };
        match offer {
            Offer::Install => row.child(get(tr("Install").to_string(), cx)),
            Offer::Update { from } => row
                .child(get(trf("Update to {0}", &[&entry.version]), cx))
                .child(note(trf("Installed: {0}", &[from]), ui.text_muted)),
            Offer::Installed { version } => {
                let text = trf("Installed: {0}", &[version]);
                row.child(parts::state(text, Some(ui.success), ui.success))
            }
            Offer::Development => row.child(note(
                tr("A version under development is linked: the catalog doesn't replace it")
                    .to_string(),
                ui.amber,
            )),
            Offer::Incompatible => row.child(note(
                trf(
                    "Built for plugin API {0}; this Flux runs {1}",
                    &[&entry.api, &flux_plugin::SUPPORTED_API_VERSIONS.join(", ")],
                ),
                ui.warning,
            )),
        }
    }
}

/// What the plugin adds, from its manifest in the index.
fn contributions(entry: &IndexEntry, ui: UiColors, cx: &gpui::App) -> Div {
    let Ok(manifest) = entry.parse_manifest() else {
        return broken_manifest(ui);
    };
    let names = manager::ContributionNames {
        themes: entry
            .themes
            .iter()
            .map(|theme| (theme.name.clone(), theme.appearance.clone()))
            .collect(),
        icon_themes: entry.icon_themes.clone(),
        problems: Vec::new(),
    };
    let translate = |text: &str| {
        crate::agents::actions::substitute_agent(entry.translate(lang_code(), text), cx)
    };
    manager::contributions_list(
        manager::contribution_sections(&manifest, &translate, names, ui),
        ui,
    )
}
