use flux_plugin::catalog::{Category, IndexEntry};
use flux_plugin::registry::PluginSource;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Entity, FocusHandle, Focusable, FontWeight, Hsla,
    Render, SharedString, WeakEntity, Window, div, px,
};

use crate::app::feedback;
use crate::base::icons::{IconName, icon};
use crate::base::input::{InputEvent, TextInput};
use crate::base::theme::{self, Theme};
use crate::base::{components as ui, notifications};
use crate::i18n::{lang_code, tr, trf};
use crate::plugins::ui::catalog::{
    Catalog, Offer, PluginCatalog, Tab, broken_manifest, cancel, category_label, ensure_fresh,
    entry_icon, error, fetch, index, install, is_loading, matches, note, offer, peek, progress,
    readme_body, size_label,
};
use crate::plugins::{PluginStore, manager};
use crate::workspace::Workspace;

/// The list of plugins; the details take the rest of the page (as on the Installed tab).
const LIST_WIDTH: f32 = 284.;

const LIST_ICON: f32 = 18.;

const DETAILS_ICON: f32 = 30.;

const TABS_HEIGHT: f32 = 34.;

impl Focusable for PluginCatalog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl PluginCatalog {
    pub fn new(
        plugins: Entity<PluginStore>,
        workspace: WeakEntity<Workspace>,
        cx: &mut Context<Self>,
    ) -> Self {
        let search =
            cx.new(|cx| TextInput::new(tr("Search the Marketplace"), cx).icon(IconName::Search));
        let subscriptions = vec![
            cx.subscribe(&search, |this, _, _: &InputEvent, cx| {
                this.keep_selection_listed(cx);
                cx.notify()
            }),
            cx.observe(&plugins, |_, _, cx| cx.notify()),
            cx.observe_global::<Catalog>(|this, cx| {
                this.keep_selection_listed(cx);
                cx.notify()
            }),
        ];
        index(cx);
        ensure_fresh(cx);
        let mut catalog = Self {
            plugins,
            workspace,
            search,
            category: None,
            selected: None,
            tab: Tab::Overview,
            #[cfg(feature = "scenario")]
            scenario_install: std::env::var("FLUX_SCENARIO_CATALOG_INSTALL").ok(),
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        #[cfg(feature = "scenario")]
        if let Ok(id) = std::env::var("FLUX_SCENARIO_CATALOG_PLUGIN") {
            catalog.selected = Some(id.into());
        }
        #[cfg(feature = "scenario")]
        if let Ok(tab) = std::env::var("FLUX_SCENARIO_CATALOG_TAB") {
            catalog.tab = match tab.as_str() {
                "permissions" => Tab::Permissions,
                "contributions" => Tab::Contributions,
                _ => Tab::Overview,
            };
        }
        catalog.keep_selection_listed(cx);
        catalog
    }

    pub fn focus_search(&self, window: &mut Window, cx: &App) {
        window.focus(&self.search.focus_handle(cx));
    }

    /// The published plugins the list shows: the category's, those the search finds.
    fn listed(&self, cx: &App) -> Vec<IndexEntry> {
        let Some(index) = peek(cx) else {
            return Vec::new();
        };
        let query = self.search.read(cx).text().trim().to_lowercase();
        index
            .plugins
            .iter()
            .filter(|entry| {
                self.category
                    .is_none_or(|category| entry.categories.contains(&category))
            })
            .filter(|entry| query.is_empty() || matches(entry, &query))
            .cloned()
            .collect()
    }

    fn keep_selection_listed(&mut self, cx: &mut Context<Self>) {
        let listed = self.listed(cx);
        let kept = self
            .selected
            .as_ref()
            .is_some_and(|id| listed.iter().any(|entry| entry.id == id.as_ref()));
        if !kept {
            self.selected = listed.first().map(|entry| entry.id.clone().into());
        }
    }

    fn select(&mut self, id: SharedString, cx: &mut Context<Self>) {
        if self.selected.as_ref() != Some(&id) {
            self.selected = Some(id);
            self.tab = Tab::Overview;
            cx.notify();
        }
    }

    pub fn select_next(&mut self, step: isize, cx: &mut Context<Self>) {
        let listed = self.listed(cx);
        if listed.is_empty() {
            return;
        }
        let current = self
            .selected
            .as_ref()
            .and_then(|id| listed.iter().position(|entry| entry.id == id.as_ref()));
        let next = match current {
            Some(index) => (index as isize + step).clamp(0, listed.len() as isize - 1) as usize,
            None => 0,
        };
        self.select(listed[next].id.clone().into(), cx);
    }

    fn set_category(&mut self, category: Option<Category>, cx: &mut Context<Self>) {
        self.category = category;
        self.keep_selection_listed(cx);
        cx.notify();
    }

    fn install(&mut self, entry: IndexEntry, window: &mut Window, cx: &mut Context<Self>) {
        install(entry, self.workspace.clone(), window, cx);
    }

    fn retry(&mut self, cx: &mut Context<Self>) {
        cx.default_global::<Catalog>().error = None;
        fetch(cx).detach();
    }
}

impl PluginCatalog {
    fn render_categories(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let chips = std::iter::once(None)
            .chain(Category::ALL.into_iter().map(Some))
            .map(|category| {
                let active = self.category == category;
                div()
                    .id(SharedString::from(format!(
                        "catalog-category-{}",
                        category_label(category)
                    )))
                    .px_1p5()
                    .h(px(22.))
                    .flex()
                    .items_center()
                    .rounded(px(ui::RADIUS_SM))
                    .text_size(px(theme::TEXT_SM))
                    .cursor_pointer()
                    .when(active, |chip| {
                        chip.bg(ui.accent_soft).text_color(ui.accent_text)
                    })
                    .when(!active, |chip| {
                        chip.text_color(ui.text_muted)
                            .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.set_category(category, cx)
                    }))
                    .child(category_label(category))
            });
        div()
            .flex()
            .flex_wrap()
            .gap_0p5()
            .px_2()
            .pb_2()
            .children(chips)
    }

    fn render_list(&self, listed: &[IndexEntry], cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let any = peek(cx).is_some_and(|index| !index.plugins.is_empty());
        let body = if listed.is_empty() {
            let (title, hint) = if peek(cx).is_none() {
                if is_loading(cx) {
                    (tr("Loading the catalog…"), "")
                } else {
                    (
                        tr("The catalog isn't loaded"),
                        tr("Flux reads it from the catalog's repository on GitHub."),
                    )
                }
            } else if any {
                (
                    tr("Nothing found"),
                    tr("Search looks in names, descriptions, authors and languages."),
                )
            } else {
                (tr("The catalog is empty"), "")
            };
            div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .px_4()
                .text_center()
                .child(icon(IconName::Puzzle, ui.dim).size(px(24.)))
                .child(div().text_color(ui.text_muted).child(title))
                .when(!hint.is_empty(), |column| {
                    column.child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.dim)
                            .child(hint),
                    )
                })
                .into_any_element()
        } else {
            let offers: Vec<Offer> = {
                let store = self.plugins.read(cx);
                listed.iter().map(|entry| offer(entry, store)).collect()
            };
            let rows: Vec<AnyElement> = listed
                .iter()
                .zip(offers)
                .map(|(entry, offer)| self.render_row(entry, offer, cx).into_any_element())
                .collect();
            div()
                .id("catalog-list")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px_1()
                .pb_1()
                .flex()
                .flex_col()
                .gap_0p5()
                .children(rows)
                .into_any_element()
        };
        div()
            .flex_none()
            .w(px(LIST_WIDTH))
            .h_full()
            .flex()
            .flex_col()
            .rounded(px(ui::RADIUS_MD))
            .border_1()
            .border_color(ui.island_border)
            .child(div().flex_none().p_2().child(self.search.clone()))
            .child(self.render_categories(cx))
            .child(body)
    }

    /// A plugin in the list: its icon, name and author, what it is, and what the catalog offers.
    fn render_row(
        &self,
        entry: &IndexEntry,
        offer: Offer,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let ui = Theme::ui(cx);
        let selected = self
            .selected
            .as_ref()
            .is_some_and(|id| id.as_ref() == entry.id);
        let id = SharedString::from(entry.id.clone());
        let installing = progress(&entry.id, cx);
        let language = lang_code();
        let (status, status_color): (String, Hsla) = match (&installing, &offer) {
            (Some(progress), _) => (progress.label(), ui.accent_text),
            (None, Offer::Install) => (
                entry.translate(language, &entry.description).to_string(),
                ui.dim,
            ),
            (None, Offer::Update { .. }) => (
                trf("Update available: {0}", &[&entry.version]),
                ui.accent_text,
            ),
            (None, Offer::Installed { version }) => (trf("Installed: {0}", &[version]), ui.success),
            (None, Offer::Development) => (tr("Under development").to_string(), ui.amber),
            (None, Offer::Incompatible) => (tr("Needs a newer Flux").to_string(), ui.warning),
        };
        let trailing = match (&installing, &offer) {
            (None, Offer::Install) => Some(
                ui::text_button(
                    SharedString::from(format!("catalog-install-{}", entry.id)),
                    tr("Install"),
                    false,
                    ui,
                )
                .on_click(cx.listener({
                    let entry = entry.clone();
                    move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.install(entry.clone(), window, cx)
                    }
                }))
                .into_any_element(),
            ),
            (None, Offer::Update { .. }) => Some(
                ui::text_button(
                    SharedString::from(format!("catalog-update-{}", entry.id)),
                    tr("Update"),
                    false,
                    ui,
                )
                .on_click(cx.listener({
                    let entry = entry.clone();
                    move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.install(entry.clone(), window, cx)
                    }
                }))
                .into_any_element(),
            ),
            _ => None,
        };
        let author = entry.authors.first().cloned().unwrap_or_default();
        div()
            .id(SharedString::from(format!("catalog-row-{}", entry.id)))
            .flex()
            .items_center()
            .gap_2p5()
            .px_2()
            .py_1p5()
            .rounded(px(ui::RADIUS_SM))
            .cursor_pointer()
            .when(selected, |row| row.bg(ui.list_selected))
            .when(!selected, |row| row.hover(move |style| style.bg(ui.hover)))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.select(id.clone(), cx)))
            .child(entry_icon(entry, LIST_ICON, ui.text_muted))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap_1p5()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(ui.foreground)
                                    .child(entry.translate(language, &entry.name).to_string()),
                            )
                            .when(!author.is_empty(), |line| {
                                line.child(
                                    div()
                                        .flex_none()
                                        .max_w(px(90.))
                                        .truncate()
                                        .text_size(px(theme::TEXT_XS))
                                        .text_color(ui.dim)
                                        .child(author),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(status_color)
                            .truncate()
                            .child(status),
                    ),
            )
            .children(trailing)
    }

    /// The selected plugin: who it is, Install / Update, the tabs.
    fn render_details(&self, entry: &IndexEntry, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let store = self.plugins.read(cx);
        let offer = offer(entry, store);
        let manifest = entry.parse_manifest().ok();
        let mut meta: Vec<AnyElement> = Vec::new();
        if !entry.authors.is_empty() {
            meta.push(
                div()
                    .min_w_0()
                    .truncate()
                    .child(entry.authors.join(", "))
                    .into_any_element(),
            );
        }
        if let Some(repository) = entry.repository.clone() {
            let shown = repository
                .trim_start_matches("https://")
                .trim_start_matches("http://")
                .to_string();
            meta.push(
                div()
                    .id("catalog-repository")
                    .min_w_0()
                    .truncate()
                    .text_color(ui.accent_text)
                    .cursor_pointer()
                    .hover(|style| style.underline())
                    .on_click(move |_, _, cx| cx.open_url(&repository))
                    .child(shown)
                    .into_any_element(),
            );
        }
        let badges = entry
            .categories
            .iter()
            .map(|category| ui::badge(category_label(Some(*category)), ui.text_muted));
        let identity = div()
            .flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .flex_none()
                    .size(px(DETAILS_ICON + 14.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(ui::RADIUS_MD))
                    .bg(ui.input_background)
                    .border_1()
                    .border_color(ui.island_border)
                    .child(entry_icon(entry, DETAILS_ICON - 8., ui.accent_text)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(theme::TEXT_LG))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(entry.translate(lang_code(), &entry.name).to_string()),
                            )
                            .child(ui::badge(entry.version.clone(), ui.text_muted))
                            .children(badges),
                    )
                    .when(!meta.is_empty(), |column| {
                        column.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .text_size(px(theme::TEXT_SM))
                                .text_color(ui.text_muted)
                                .children(manager::dot_separated(meta, ui)),
                        )
                    }),
            );
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .rounded(px(ui::RADIUS_MD))
            .border_1()
            .border_color(ui.island_border)
            .child(
                div()
                    .flex_none()
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(identity)
                    .child(self.render_buttons(entry, &offer, cx)),
            )
            .child(self.render_tabs(cx))
            .child(ui::divider(ui))
            .child(
                div()
                    .id("catalog-tab-content")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_3()
                    .child(match self.tab {
                        Tab::Overview => self.render_overview(entry, cx),
                        Tab::Permissions => match &manifest {
                            Some(manifest) => manager::permissions_view(manifest, ui),
                            None => broken_manifest(ui),
                        },
                        Tab::Contributions => match &manifest {
                            Some(manifest) => {
                                let names = manager::ContributionNames {
                                    themes: entry
                                        .themes
                                        .iter()
                                        .map(|theme| (theme.name.clone(), theme.appearance.clone()))
                                        .collect(),
                                    icon_themes: entry.icon_themes.clone(),
                                    problems: Vec::new(),
                                };
                                manager::contributions_list(
                                    manager::contribution_sections(
                                        manifest,
                                        &|text| {
                                            crate::agents::actions::substitute_agent(
                                                entry.translate(lang_code(), text),
                                                cx,
                                            )
                                        },
                                        names,
                                        ui,
                                    ),
                                    ui,
                                )
                            }
                            None => broken_manifest(ui),
                        },
                    }),
            )
    }

    fn render_buttons(&self, entry: &IndexEntry, offer: &Offer, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let mut items: Vec<AnyElement> = Vec::new();
        if let Some(progress) = progress(&entry.id, cx) {
            items.push(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().w(px(140.)).child(notifications::progress_bar(
                        match progress.fraction() {
                            Some(fraction) if !progress.installing() => {
                                notifications::Progress::Fraction(fraction)
                            }
                            _ => notifications::Progress::Indeterminate,
                        },
                        ui,
                    )))
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.text_muted)
                            .child(progress.label()),
                    )
                    .into_any_element(),
            );
            if !progress.installing() {
                let id = entry.id.clone();
                items.push(
                    ui::text_button("catalog-cancel", tr("Cancel"), false, ui)
                        .on_click(move |_, _, cx| cancel(&id, cx))
                        .into_any_element(),
                );
            }
        } else {
            match offer {
                Offer::Install => {
                    let entry = entry.clone();
                    items.push(
                        ui::primary_button("catalog-install", tr("Install"), true, ui)
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.install(entry.clone(), window, cx)
                            }))
                            .into_any_element(),
                    );
                }
                Offer::Update { from } => {
                    let label = trf("Update to {0}", &[&entry.version]);
                    let entry = entry.clone();
                    items.push(
                        ui::primary_button("catalog-update", label, true, ui)
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.install(entry.clone(), window, cx)
                            }))
                            .into_any_element(),
                    );
                    items.push(note(trf("Installed: {0}", &[from]), ui.dim));
                }
                Offer::Installed { version } => {
                    items.push(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.success)
                            .child(icon(IconName::CheckCircle, ui.success).size(px(14.)))
                            .child(trf("Installed: {0}", &[version]))
                            .into_any_element(),
                    );
                }
                Offer::Development => items.push(note(
                    tr("A version under development is linked: the catalog doesn't replace it")
                        .to_string(),
                    ui.amber,
                )),
                Offer::Incompatible => items.push(note(
                    trf(
                        "Built for plugin API {0}; this Flux runs {1}",
                        &[&entry.api, &flux_plugin::SUPPORTED_API_VERSIONS.join(", ")],
                    ),
                    ui.warning,
                )),
            }
        }
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .children(items)
    }

    fn render_tabs(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let tabs = Tab::ALL.into_iter().map(|tab| {
            let active = self.tab == tab;
            let group = SharedString::from(format!("catalog-tab-{tab:?}"));
            div()
                .id(group.clone())
                .group(group.clone())
                .relative()
                .h_full()
                .flex()
                .items_center()
                .cursor_pointer()
                .child(
                    // An id: the label's color fades under the pointer.
                    ui::section_label(tab.label(), ui)
                        .id("label")
                        .when(active, |label| label.text_color(ui.foreground))
                        .when(!active, |label| {
                            label.group_hover(group.clone(), move |style| {
                                style.text_color(ui.text_muted)
                            })
                        }),
                )
                .when(active, |tab| {
                    tab.child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom(px(6.))
                            .h(px(2.))
                            .rounded(px(1.))
                            .bg(ui.accent),
                    )
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.tab = tab;
                    cx.notify()
                }))
        });
        div()
            .flex_none()
            .h(px(TABS_HEIGHT))
            .px_3()
            .flex()
            .items_center()
            .gap_4()
            .children(tabs)
    }

    /// The description and the README, then the facts.
    fn render_overview(&self, entry: &IndexEntry, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let theme = Theme::get(cx);
        let mut column = div().flex().flex_col().gap_4();
        if !entry.description.trim().is_empty() {
            column = column.child(
                div()
                    .text_color(ui.foreground)
                    .child(entry.translate(lang_code(), &entry.description).to_string()),
            );
        }
        if let Some(readme) = entry
            .readme
            .as_deref()
            .map(|readme| readme_body(readme, &entry.name, &entry.description))
            .filter(|readme| !readme.trim().is_empty())
        {
            column = column.child(crate::base::markdown::render(
                &crate::base::markdown::parse(&readme),
                ui.foreground,
                theme,
            ));
        }
        let mut facts: Vec<(&'static str, AnyElement)> = vec![
            (tr("Identifier"), manager::code_text(entry.id.clone(), ui)),
            (tr("Plugin API"), manager::code_text(entry.api.clone(), ui)),
            (
                tr("Download"),
                div()
                    .text_color(ui.text_muted)
                    .child(size_label(entry.size))
                    .into_any_element(),
            ),
        ];
        if let Some(updated) = &entry.updated {
            facts.push((
                tr("Updated"),
                div()
                    .text_color(ui.text_muted)
                    .child(updated.clone())
                    .into_any_element(),
            ));
        }
        if !entry.languages.is_empty() {
            let languages = entry
                .languages
                .iter()
                .map(|language| language.name.clone())
                .collect::<Vec<_>>()
                .join(", ");
            facts.push((
                tr("Languages"),
                div()
                    .text_color(ui.text_muted)
                    .child(languages)
                    .into_any_element(),
            ));
        }
        // Where its problems go (part 10.6), with the version installed here, if it is.
        let installed = self.plugins.read(cx).plugin(&entry.id);
        let report = feedback::PluginReport {
            id: entry.id.clone(),
            name: entry.name.clone(),
            version: installed
                .map(|plugin| plugin.entry.manifest.version.clone())
                .unwrap_or_else(|| entry.version.clone()),
            repository: entry.repository.clone(),
            bundled: installed.is_some_and(|plugin| plugin.source() == PluginSource::Bundled),
        };
        if let Some(link) = feedback::report_issue_link("catalog-report-issue", report, ui) {
            facts.push((tr("Feedback"), link));
        }
        column
            .child(ui::divider(ui))
            .child(manager::facts_view(facts, ui))
    }
}

impl Render for PluginCatalog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A scenario can't click Install: it names the plugin in the environment.
        #[cfg(feature = "scenario")]
        if let Some(entry) = self
            .scenario_install
            .as_ref()
            .and_then(|id| peek(cx).and_then(|index| index.plugin(id).cloned()))
        {
            self.scenario_install = None;
            cx.defer_in(window, move |this, window, cx| {
                this.install(entry, window, cx)
            });
        }
        #[cfg(not(feature = "scenario"))]
        let _ = window;
        let ui = Theme::ui(cx);
        let listed = self.listed(cx);
        let selected = self
            .selected
            .as_ref()
            .and_then(|id| listed.iter().find(|entry| entry.id == id.as_ref()))
            .cloned();
        let details = match (selected, error(cx)) {
            (Some(entry), _) => self.render_details(&entry, cx).into_any_element(),
            (None, Some(error)) if peek(cx).is_none() => div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .px_6()
                .text_center()
                .rounded(px(ui::RADIUS_MD))
                .border_1()
                .border_color(ui.island_border)
                .child(icon(IconName::Warning, ui.warning).size(px(22.)))
                .child(
                    div()
                        .text_color(ui.foreground)
                        .child(tr("Couldn't load the catalog")),
                )
                .child(
                    div()
                        .max_w(px(420.))
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.dim)
                        .child(error),
                )
                .child(
                    ui::primary_button("catalog-retry", tr("Retry"), true, ui)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.retry(cx))),
                )
                .into_any_element(),
            (None, _) => div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(ui::RADIUS_MD))
                .border_1()
                .border_color(ui.island_border)
                .text_color(ui.dim)
                .child(if is_loading(cx) {
                    tr("Loading the catalog…")
                } else {
                    tr("Select a plugin to see its details")
                })
                .into_any_element(),
        };
        div()
            .track_focus(&self.focus_handle)
            .flex_1()
            .min_h_0()
            .px_4()
            .pb_4()
            .flex()
            .gap_3()
            .child(self.render_list(&listed, cx))
            .child(details)
    }
}
