use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use flux_plugin::catalog::{Category, IndexEntry};
use gpui::prelude::*;
use gpui::{
    AnyElement, AnyWindowHandle, App, ClickEvent, Context, Div, FontWeight, Hsla, IntoElement,
    Render, SharedString, Window, div, px,
};

use crate::base::icons::{self, IconName, icon};
use crate::base::notifications::{Progress, progress_bar};
use crate::base::theme::{self, Theme, UiColors};
use crate::base::{components as ui, settings};
use crate::i18n::{lang_code, tr, trn};
use crate::plugins::catalog;
use crate::welcome::ui::guide::{by_tab, heading};
use crate::welcome::ui::languages::{
    Catalog, EVERYWHERE, Language, LanguagesStep, TileState, found_on_this_mac, is_program,
    preselected, search_dirs, shade,
};

const TILE_HEIGHT: f32 = 50.;

/// The tiles in a row, and how many stand there while the catalog is read.
const COLUMNS: u16 = 3;

const LOADING: usize = 9;

/// The languages in the order of the slide, the most common first; the catalog's other languages
/// follow them by name.
pub(in crate::welcome::ui::languages) const ORDER: &[&str] = &[
    "flux.rust",
    "flux.python",
    "flux.go",
    "flux.cpp",
    "flux.markdown",
    "flux.toml",
    "flux.yaml",
    "flux.json",
    "flux.html",
    "flux.css",
    "flux.shell",
    "flux.dockerfile",
    "flux.sql",
    "flux.makefile",
];

impl LanguagesStep {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        // The catalog is read once per run; its disk cache is drawn meanwhile.
        catalog::index(cx);
        catalog::ensure_fresh(cx);
        let find = cx.background_spawn(async move {
            let home = flux_platform::paths::home().unwrap_or_default();
            let path = flux_plugin::login_env()
                .iter()
                .find(|(name, _)| name == "PATH")
                .map(|(_, value)| value.clone())
                .unwrap_or_default();
            found_on_this_mac(&search_dirs(&path, &home), is_program)
        });
        let found = cx.spawn(async move |this, cx| {
            let found = find.await;
            this.update(cx, |this, cx| {
                this.found = Some(found);
                this.choose_found();
                this.recount(cx);
                cx.notify();
                // The guide's main button tells how many will be installed.
                cx.refresh_windows();
            })
            .ok();
        });
        let mut step = Self {
            catalog: None,
            found: None,
            chosen: BTreeSet::new(),
            touched: false,
            installed: None,
            failed: HashMap::new(),
            done: HashSet::new(),
            pending: 0,
            _tasks: vec![found],
        };
        step.read_installed(cx);
        step
    }

    /// The main button's label while this slide shows ("Install 4 and Continue"); `None` —
    /// Continue.
    pub fn next_label(&self) -> Option<SharedString> {
        (self.pending > 0).then(|| {
            trn(
                self.pending,
                "Install {n} and Continue",
                "Install {n} and Continue",
            )
            .into()
        })
    }

    /// Continue: the chosen languages' plugins start installing (in the background; they go on
    /// while the guide shows other slides).
    pub fn install_chosen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.refresh_catalog(cx);
        let installed = self.installed.clone().unwrap_or_default();
        let entries: Vec<IndexEntry> = self
            .chosen
            .iter()
            .filter(|id| !installed.contains(*id) && catalog::progress(id, cx).is_none())
            .filter_map(|id| self.language(id).map(|language| (*language.entry).clone()))
            .collect();
        for entry in entries {
            self.install(entry, window.window_handle(), cx);
        }
        self.recount(cx);
    }

    fn install(&mut self, entry: IndexEntry, window: AnyWindowHandle, cx: &mut Context<Self>) {
        let id = entry.id.clone();
        self.failed.remove(&id);
        let install = catalog::install_quietly(entry, Some(window), cx);
        // Detached: the install goes on even if the guide closes meanwhile.
        cx.spawn(async move |this, cx| {
            let result = install.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(true) => {
                        this.done.insert(id);
                    }
                    Ok(false) => {}
                    Err(reason) => {
                        this.failed.insert(id, reason);
                    }
                }
                this.read_installed(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Reads which plugins Flux has (in the background), then counts again.
    fn read_installed(&mut self, cx: &mut Context<Self>) {
        let dev = settings::dev_plugins(cx);
        let scan = cx.background_spawn(async move {
            flux_plugin::registry::scan(crate::plugins::bundled::plugins(), &dev)
                .plugins
                .into_iter()
                .map(|entry| entry.id().to_string())
                .collect::<HashSet<String>>()
        });
        self._tasks.push(cx.spawn(async move |this, cx| {
            let installed = scan.await;
            this.update(cx, |this, cx| {
                this.installed = Some(installed);
                this.recount(cx);
                cx.notify();
                cx.refresh_windows();
            })
            .ok();
        }));
    }

    /// Until the user touches a tile, the found languages (and what comes along with them) are the
    /// choice.
    fn choose_found(&mut self) {
        if self.touched {
            return;
        }
        let Some(found) = &self.found else {
            return;
        };
        self.chosen = preselected(found);
    }

    fn recount(&mut self, cx: &App) {
        let installed = self.installed.clone().unwrap_or_default();
        self.pending = self
            .chosen
            .iter()
            .filter(|id| {
                !installed.contains(*id)
                    && catalog::progress(id, cx).is_none()
                    && self.language(id).is_some()
            })
            .count();
    }

    fn language(&self, id: &str) -> Option<&Language> {
        self.catalog
            .as_ref()?
            .languages
            .iter()
            .find(|language| language.entry.id == id)
    }

    /// The catalog's language plugins, read again when the index changed.
    fn refresh_catalog(&mut self, cx: &App) {
        let Some(index) = catalog::peek(cx) else {
            return;
        };
        if self
            .catalog
            .as_ref()
            .is_some_and(|catalog| Arc::ptr_eq(&catalog.index, &index))
        {
            return;
        }
        let mut languages: Vec<Language> = index
            .plugins
            .iter()
            .filter(|entry| {
                entry.compatible()
                    && entry.categories.contains(&Category::Languages)
                    && !entry.languages.is_empty()
            })
            .map(|entry| {
                let manifest = entry.parse_manifest().ok();
                Language {
                    name: if entry.id == "flux.cpp" {
                        tr("C · C++").into()
                    } else {
                        entry.translate(lang_code(), &entry.name).to_string().into()
                    },
                    server: manifest
                        .as_ref()
                        .is_some_and(|manifest| !manifest.language_servers.is_empty()),
                    color: manifest.and_then(|manifest| {
                        manifest
                            .languages
                            .into_iter()
                            .find_map(|language| language.icon_color)
                    }),
                    entry: Arc::new(entry.clone()),
                }
            })
            .collect();
        languages.sort_by(|a, b| {
            let place = |id: &str| ORDER.iter().position(|known| *known == id);
            match (place(&a.entry.id), place(&b.entry.id)) {
                (Some(a), Some(b)) => a.cmp(&b),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => a.name.cmp(&b.name),
            }
        });
        self.catalog = Some(Catalog { index, languages });
    }

    fn toggle(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.touched = true;
        if !self.chosen.remove(id) {
            self.chosen.insert(id.to_string());
        }
        self.recount(cx);
        cx.notify();
        // The guide's main button counts the chosen ones.
        window.refresh();
    }

    /// How the language of a tile is.
    fn state(&self, language: &Language, cx: &App) -> TileState {
        let id = &language.entry.id;
        let installed = self.installed.as_ref();
        if installed.is_some_and(|installed| installed.contains(id)) {
            return TileState::Installed;
        }
        if let Some(progress) = catalog::progress(id, cx) {
            return TileState::Installing(progress);
        }
        if self.failed.contains_key(id) {
            return TileState::Failed;
        }
        TileState::Offered(self.chosen.contains(id))
    }

    /// What is said under the language's name.
    fn note(&self, language: &Language, state: &TileState, ui: UiColors) -> (SharedString, Hsla) {
        let id = &language.entry.id;
        let found = self.found.as_ref();
        match state {
            TileState::Installed if self.done.contains(id) => {
                (tr("Ready to use").into(), ui.success)
            }
            TileState::Installed => (tr("Already installed").into(), ui.text_muted),
            TileState::Installing(progress) if progress.installing() => {
                (tr("Installing…").into(), ui.text_muted)
            }
            TileState::Installing(progress) => (progress.label().into(), ui.text_muted),
            TileState::Failed => (tr("Couldn't install").into(), ui.error),
            TileState::Offered(_) if found.is_some_and(|found| found.contains(id)) => {
                (tr("Found on this Mac").into(), ui.success)
            }
            TileState::Offered(_) if EVERYWHERE.contains(&id.as_str()) => {
                (tr("In every project").into(), ui.text_muted)
            }
            TileState::Offered(_) if language.server => {
                (tr("Highlighting, errors, completion").into(), ui.text_muted)
            }
            TileState::Offered(_) => (tr("Highlighting").into(), ui.text_muted),
        }
    }

    /// A language: a click checks it, or installs it anew after a failure.
    fn render_tile(&self, index: usize, language: &Language, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let state = self.state(language, cx);
        let (note, color) = self.note(language, &state, ui);
        let id = language.entry.id.clone();
        let bar = match &state {
            TileState::Installing(progress) => Some(progress_bar(
                match progress.fraction() {
                    Some(done) if !progress.installing() => Progress::Fraction(done),
                    _ => Progress::Indeterminate,
                },
                ui,
            )),
            _ => None,
        };
        let mark = match &state {
            TileState::Installed => Some(
                icon(IconName::Check, ui.text_muted)
                    .size(px(15.))
                    .into_any_element(),
            ),
            TileState::Installing(_) => None,
            TileState::Failed => Some(
                div()
                    .flex_none()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.accent_text)
                    .child(tr("Retry"))
                    .into_any_element(),
            ),
            TileState::Offered(chosen) => {
                let id = SharedString::from(format!("welcome-language-check-{id}"));
                let check = ui::checkbox(id, ui::CheckState::from_bool(*chosen), ui);
                Some(check.into_any_element())
            }
        };
        let shade = shade(language.color.as_deref(), ui);
        let picture = catalog::entry_icon(&language.entry, 19., shade);
        let tile = tile(picture, language.name.clone(), note, color, bar, ui)
            .children(mark)
            .id(("welcome-language", index));
        if !matches!(state, TileState::Failed | TileState::Offered(_)) {
            return tile.into_any_element();
        }
        let entry = (*language.entry).clone();
        by_tab(tile, ui)
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                if this.failed.contains_key(&id) {
                    this.install(entry.clone(), window.window_handle(), cx);
                    this.recount(cx);
                    cx.notify();
                } else {
                    this.toggle(&id, window, cx);
                }
            }))
            .into_any_element()
    }

    /// The tiles, or what stands in their place while there is no catalog.
    fn render_catalog(&self, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let grid = div().grid().grid_cols(COLUMNS).gap(px(8.));
        let Some(known) = &self.catalog else {
            if catalog::error(cx).is_some() && !catalog::is_loading(cx) {
                return render_unreachable(cx);
            }
            let waiting = (0..LOADING).map(|_| empty_tile(ui).child(ui::skeleton(150., ui)));
            return grid.children(waiting).into_any_element();
        };
        let script = icons::file_icon("index.ts", &ui).render().size(px(19.));
        let built_in = tile(
            script.into_any_element(),
            tr("JavaScript · TypeScript").into(),
            tr("Come with Flux").into(),
            ui.text_muted,
            None::<Div>,
            ui,
        );
        let tiles: Vec<AnyElement> = known
            .languages
            .iter()
            .enumerate()
            .map(|(index, language)| self.render_tile(index, language, cx))
            .collect();
        grid.child(built_in).children(tiles).into_any_element()
    }
}

/// The frame of a tile.
fn empty_tile(ui: UiColors) -> Div {
    div()
        .min_w_0()
        .h(px(TILE_HEIGHT))
        .px(px(11.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(ui::RADIUS_MD))
        .border_1()
        .border_color(ui.island_border)
        .bg(ui.island)
}

/// A tile: the language's icon, its name, what is said about it, the bar of its install.
fn tile(
    picture: AnyElement,
    name: SharedString,
    note: SharedString,
    color: Hsla,
    bar: Option<impl IntoElement>,
    ui: UiColors,
) -> Div {
    empty_tile(ui).child(picture).child(
        div()
            .flex_1()
            .min_w_0()
            .child(div().truncate().font_weight(FontWeight::MEDIUM).child(name))
            .child(
                div()
                    .truncate()
                    .text_size(px(theme::TEXT_XS + 0.5))
                    .text_color(color)
                    .child(note),
            )
            .children(bar),
    )
}

/// The catalog can't be reached: the languages wait for Settings.
fn render_unreachable(cx: &mut Context<LanguagesStep>) -> AnyElement {
    let ui = Theme::ui(cx);
    let retry = ui::text_button("welcome-catalog-retry", tr("Retry"), false, ui).on_click(
        cx.listener(|_, _: &ClickEvent, _, cx| {
            catalog::fetch(cx).detach();
            cx.notify();
        }),
    );
    ui::empty_state(
        IconName::Globe,
        tr("The Catalog Can’t Be Reached"),
        tr("Languages can be installed later: Settings → Plugins."),
        ui,
    )
    .child(by_tab(retry, ui).mt(px(6.)))
    .into_any_element()
}

impl Render for LanguagesStep {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        // The catalog may have just come, an install started or ended: the guide's main button,
        // drawn before this slide, says the new count on the next frame (a refresh asked for
        // while the window draws is dropped, so it is asked for after).
        let pending = self.pending;
        self.refresh_catalog(cx);
        self.recount(cx);
        if self.pending != pending {
            cx.defer_in(window, |_, window, _| window.refresh());
        }
        div()
            .child(heading(
                tr("What Do You Write In?"),
                tr(
                    "The languages found on this Mac are checked. Flux installs their plugins from the catalog; a language server comes by itself when you open the first file.",
                ),
                ui,
            ))
            .child(self.render_catalog(cx))
            .child(
                div()
                    .mt(px(12.))
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(tr(
                        "Themes, file icons and tools are in the Marketplace: Settings → Plugins.",
                    )),
            )
    }
}
