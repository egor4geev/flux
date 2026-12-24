use std::collections::HashMap;

use flux_plugin::manifest::{SettingKind, SettingSpec};
use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Entity, Render, ScrollHandle, SharedString, Window, div};

use crate::base::motion::Disclosure;
use crate::base::params::{Control, Item, Line, Param, ParamRow, Section, card, column, note};
use crate::base::theme::{Theme, UiColors};
use crate::i18n::tr;
use crate::model::settings::{
    KeptSecrets, SettingRow, look_for_secrets, plugin_params, setting_id, setting_rows, told,
    tools_heading,
};
use crate::ui::settings::{AddRecord, OPEN_PAGE, PluginSettingsPage};
use crate::view::PluginView;
use crate::{PluginStatus, PluginStore, ToolKey};

/// A text longer than this by default takes the whole width: a query, a template.
const LONG: usize = 30;

impl PluginSettingsPage {
    /// The page of `plugin`, scrolled in `scroll`.
    pub fn new(
        plugin: SharedString,
        plugins: Entity<PluginStore>,
        scroll: ScrollHandle,
        cx: &mut Context<Self>,
    ) -> Self {
        look_for_secrets(&plugin, &plugins, cx);
        let _subscription = cx.observe(&plugins, |this, _, cx| {
            this.sync_blocks(cx);
            cx.notify();
        });
        Self {
            plugin,
            plugins,
            cards: HashMap::new(),
            next_card: 0,
            disclosure: Disclosure::default(),
            scroll,
            in_sight: false,
            _subscription,
        }
    }

    /// A manifest string in the interface language, with `{agent}` substituted.
    pub(super) fn tr(&self, text: &str, cx: &App) -> SharedString {
        told(&self.plugin, text, &self.plugins, cx)
    }

    /// The settings of the manifest as it is now: the plugin may have been updated under the page.
    pub(super) fn specs(&self, cx: &App) -> Vec<SettingSpec> {
        self.plugins
            .read(cx)
            .plugin(&self.plugin)
            .map(|state| state.entry.manifest.settings.clone())
            .unwrap_or_default()
    }

    /// The page comes into sight in Settings or leaves it: its blocks (API 0.5) are shown or
    /// hidden, and their plugin hears it.
    pub fn set_in_sight(&mut self, in_sight: bool, cx: &mut Context<Self>) {
        self.in_sight = in_sight;
        self.sync_blocks(cx);
    }

    /// The plugin's windows drawn on the page (`location = "settings"`, API 0.5): (key, title,
    /// view), in the manifest's order.
    fn blocks(&self, cx: &App) -> Vec<(ToolKey, SharedString, Entity<PluginView>)> {
        self.plugins
            .read(cx)
            .tool_windows()
            .iter()
            .filter(|tool| tool.plugin == self.plugin && tool.in_settings())
            .map(|tool| (tool.key, tool.title.clone(), tool.view.clone()))
            .collect()
    }

    /// The blocks are as visible as the page: one that came with a plugin started (or reloaded)
    /// while the page is shown comes into sight too.
    fn sync_blocks(&mut self, cx: &mut Context<Self>) {
        let in_sight = self.in_sight;
        for (key, _, view) in self.blocks(cx) {
            if view.read(cx).is_visible() != in_sight {
                view.update(cx, |view, cx| view.set_visible(in_sight, cx));
            }
            self.plugins
                .update(cx, |store, _| store.tool_window_visibility(key, in_sight));
        }
    }

    /// Why the plugin doesn't run: its buttons and states wait for it.
    fn trouble(&self, ui: UiColors, cx: &App) -> Option<AnyElement> {
        let state = self.plugins.read(cx).plugin(&self.plugin)?;
        let PluginStatus::Stopped { error, .. } = &state.status else {
            return None;
        };
        let line = Line::new(tr("The plugin has stopped"))
            .hint(div().text_color(ui.error).child(error.clone()));
        Some(card([line], ui).into_any_element())
    }

    /// The settings from one heading to the next: their rows, then what the heading says.
    fn section(
        &mut self,
        heading: Option<&SettingSpec>,
        specs: &[SettingSpec],
        params: &mut Vec<Param>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Section {
        let ui = Theme::ui(cx);
        let title = heading.map(|spec| self.tr(&spec.title, cx));
        let mut notes: Vec<SharedString> = heading
            .and_then(|spec| spec.description.as_deref())
            .map(|text| self.tr(text, cx))
            .into_iter()
            .collect();
        let kinds: Vec<_> = specs.iter().map(|spec| &spec.kind).collect();
        let rows = setting_rows(&kinds);
        // The only setting under a heading needs no name of its own when it is a list of records.
        let alone = rows.len() == 1 && title.is_some();
        let mut section = Section::new(title.unwrap_or_default());
        let mut items: Vec<Item> = Vec::new();
        let mut cards: Vec<AnyElement> = Vec::new();
        for row in rows {
            let index = match row {
                SettingRow::Status(index, buttons) => {
                    let buttons: Vec<_> = buttons.iter().map(|&at| &specs[at]).collect();
                    items.push(self.status_line(&specs[index], &buttons, ui, cx).into());
                    continue;
                }
                SettingRow::Buttons(buttons) => {
                    let buttons: Vec<_> = buttons.iter().map(|&at| &specs[at]).collect();
                    items.push(self.buttons_line(&buttons, cx).into());
                    continue;
                }
                SettingRow::Field(index) => index,
            };
            let spec = &specs[index];
            let id = setting_id(&self.plugin, &spec.key);
            let Some(at) = params.iter().position(|param| param.id == id) else {
                continue;
            };
            let param = params.remove(at);
            if let SettingKind::Records(fields) = &spec.kind {
                if !items.is_empty() {
                    cards.push(card(std::mem::take(&mut items), ui).into_any_element());
                }
                if alone {
                    notes.extend((!param.hint.is_empty()).then(|| param.hint.clone()));
                    if param.changed() {
                        section = section.side(crate::base::params::reset_button(&param, ui));
                    }
                }
                cards.push(self.records(spec, fields, param, !alone, window, cx));
                continue;
            }
            items.push(field_row(param).into());
            if let Some(error) = KeptSecrets::error(&self.plugin, &spec.key, cx) {
                items.push(
                    Line::new("")
                        .hint(div().text_color(ui.error).child(error))
                        .into(),
                );
            }
        }
        if !items.is_empty() {
            cards.push(card(items, ui).into_any_element());
        }
        section
            .children(cards)
            .children(notes.into_iter().map(|text| note(text, ui)))
    }

    fn tools(&self, params: Vec<Param>, ui: UiColors) -> Option<Section> {
        (!params.is_empty()).then(|| {
            Section::new(tools_heading())
                .child(card(params.into_iter().map(ParamRow::new), ui))
                .child(note(
                    tr("Ask for confirmation in the chat before the agent performs an action."),
                    ui,
                ))
        })
    }
}

/// A parameter's row; a long text gets the whole width.
fn field_row(param: Param) -> ParamRow {
    let long = |value: Option<&serde_json::Value>| {
        value
            .and_then(serde_json::Value::as_str)
            .is_some_and(|text| text.chars().count() > LONG)
    };
    let wide = matches!(param.control, Control::Text { .. }) && long(param.default.as_ref());
    let row = ParamRow::new(param);
    if wide { row.wide() } else { row }
}

impl Render for PluginSettingsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let open = (cx.entity().downgrade(), window.window_handle());
        OPEN_PAGE.with(|page| *page.borrow_mut() = Some(open));
        let specs = self.specs(cx);
        let mut params = plugin_params(&self.plugin, &self.plugins, cx);
        let mut sections = Vec::new();
        let mut rest = specs.as_slice();
        while !rest.is_empty() {
            let heading = rest
                .first()
                .filter(|spec| matches!(spec.kind, SettingKind::Section));
            let body = &rest[usize::from(heading.is_some())..];
            let end = body
                .iter()
                .position(|spec| matches!(spec.kind, SettingKind::Section))
                .unwrap_or(body.len());
            sections.push(self.section(heading, &body[..end], &mut params, window, cx));
            rest = &body[end..];
        }
        // What is left are the questions about the agent tools.
        let tools = self.tools(params, ui);
        let blocks = self.blocks(cx);
        let empty = sections.is_empty() && blocks.is_empty() && tools.is_none();
        column()
            .on_action(
                cx.listener(|this, _: &AddRecord, window, cx| this.add_record_action(window, cx)),
            )
            .children(self.trouble(ui, cx))
            .children(
                blocks
                    .into_iter()
                    .map(|(_, title, view)| Section::new(title).child(view)),
            )
            .children(sections)
            .children(tools)
            .when(empty, |page| {
                page.child(note(tr("The plugin has no settings."), ui))
            })
    }
}
