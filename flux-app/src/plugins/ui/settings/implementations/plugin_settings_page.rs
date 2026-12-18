use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use flux_plugin::api::settings::SettingStatus;
use flux_plugin::api::types::CommandSource;
use flux_plugin::api::ui::Tone;
use flux_plugin::manifest::{RecordField, RecordFieldKind, SettingKind, SettingSpec};
use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Entity, FocusHandle, Focusable, Render,
    SharedString, Window, div, px,
};
use serde_json::{Map, Value};

use crate::base::dialog::Dialog;
use crate::base::icons::{self, IconName};
use crate::base::input::{InputEvent, TextInput};
use crate::base::motion::{self, TransitionExt as _};
use crate::base::prompt_input::{PromptInput, PromptInputEvent};
use crate::base::theme::{self, Theme, UiColors};
use crate::base::{components as ui, settings};
use crate::i18n::{lang_code, tr, trf};
use crate::plugins::ui::settings::{
    AddRecord, Field, FieldState, Lines, MoveRecordDown, MoveRecordUp, NextField, OPEN_PAGE,
    PAGE_CONTEXT, PluginSettingsPage, PreviousField, RECORD_CONTEXT, RecordCard, RecordInput,
    RemoveRecord, Row, Secret, ToggleRecord, busy_dot, fading_error, header, input_focus,
    parse_integer, read_error, record_is_empty, record_name, records_value, render_lines,
    save_error, tone_color,
};
use crate::plugins::view::PluginView;
use crate::plugins::{CommandOrigin, PluginStore, ToolKey};

/// How long typed text waits before the plugin learns it.
const NOTIFY_DELAY: Duration = Duration::from_millis(400);

/// A `text` setting grows to this many rows, then scrolls.
const TEXT_ROWS: usize = 10;

/// A record's multi-line field grows to this many rows.
const RECORD_TEXT_ROWS: usize = 8;

impl PluginSettingsPage {
    pub fn new(
        plugin: SharedString,
        plugins: Entity<PluginStore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let _ = window;
        let entry = plugins
            .read(cx)
            .plugin(&plugin)
            .map(|state| state.entry.clone());
        let subscription = cx.observe_in(&plugins, window, |this, _, window, cx| {
            this.sync(window, cx);
            cx.notify();
        });
        let mut page = Self {
            plugin,
            entry,
            plugins,
            fields: Vec::new(),
            generation: Rc::new(Cell::new(0)),
            _subscription: Some(subscription),
            next_card: Cell::new(0),
            disclosure: crate::base::motion::Disclosure::default(),
            in_sight: false,
        };
        let specs = page
            .entry
            .as_ref()
            .map(|entry| entry.manifest.settings.clone())
            .unwrap_or_default();
        page.fields = specs
            .into_iter()
            .enumerate()
            .map(|(index, spec)| {
                let value = page.value(&spec, cx);
                let state = page.state_for(index, &spec, &value, cx);
                Field {
                    spec,
                    state,
                    error: None,
                    synced: value,
                }
            })
            .collect();
        page.read_secrets(cx);
        page
    }

    /// A manifest string in the interface language, with `{agent}` substituted.
    fn tr(&self, text: &str, cx: &App) -> String {
        let translated = match &self.entry {
            Some(entry) => entry.translate(lang_code(), text),
            None => text,
        };
        crate::agents::actions::substitute_agent(translated, cx)
    }

    /// The setting's value: the user's, or the manifest's default.
    fn value(&self, spec: &SettingSpec, cx: &App) -> Value {
        settings::plugin_values(&self.plugin, cx)
            .get(&spec.key)
            .cloned()
            .unwrap_or_else(|| spec.default.clone())
    }

    /// The fields of a setting, filled with `value`.
    fn state_for(
        &self,
        index: usize,
        spec: &SettingSpec,
        value: &Value,
        cx: &mut Context<Self>,
    ) -> FieldState {
        match &spec.kind {
            SettingKind::Bool | SettingKind::Choice(_) => FieldState::Plain,
            SettingKind::String => {
                FieldState::Input(self.row(index, value.as_str().unwrap_or(""), cx))
            }
            SettingKind::Integer { .. } => {
                let text = value.as_i64().map(|n| n.to_string()).unwrap_or_default();
                FieldState::Input(self.row(index, &text, cx))
            }
            SettingKind::StringList => FieldState::List(
                value
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(|item| self.row(index, item, cx))
                    .collect(),
            ),
            SettingKind::Secret => FieldState::Secret(Secret {
                row: self.masked_row(index, cx),
                saved: None,
                generation: Rc::new(Cell::new(0)),
            }),
            SettingKind::Text => {
                FieldState::Lines(self.lines(index, value.as_str().unwrap_or(""), TEXT_ROWS, cx))
            }
            SettingKind::Records(fields) => {
                let records: Vec<&Value> = value.as_array().into_iter().flatten().collect();
                // A single record shows its fields at once; more — their names.
                let expanded = records.len() == 1;
                FieldState::Records(
                    records
                        .into_iter()
                        .map(|record| self.record_card(index, fields, record, expanded, cx))
                        .collect(),
                )
            }
            SettingKind::Button { .. } | SettingKind::Status | SettingKind::Section => {
                FieldState::Plain
            }
        }
    }

    /// A text field of the setting at `index`; its changes are saved.
    fn row(&self, index: usize, text: &str, cx: &mut Context<Self>) -> Row {
        let input = cx.new(|cx| {
            let mut input = TextInput::new("", cx);
            input.set_text(text, cx);
            input
        });
        self.subscribed(index, input, cx)
    }

    /// The masked field of a secret.
    fn masked_row(&self, index: usize, cx: &mut Context<Self>) -> Row {
        let input = cx.new(|cx| TextInput::new(tr("Not set"), cx).masked());
        self.subscribed(index, input, cx)
    }

    fn subscribed(&self, index: usize, input: Entity<TextInput>, cx: &mut Context<Self>) -> Row {
        let subscription = cx.subscribe(&input, move |this, _, _: &InputEvent, cx| {
            this.typed(index, cx)
        });
        Row {
            input,
            _subscription: subscription,
        }
    }

    /// Stores a value (none when it is the default) and tells the plugin: at once, or after a
    /// pause when typed.
    fn store(&mut self, index: usize, value: Value, typed: bool, cx: &mut Context<Self>) {
        self.fields[index].synced = value.clone();
        let spec = &self.fields[index].spec;
        let stored = (value != spec.default).then_some(value);
        settings::set_plugin_value(&self.plugin, &spec.key, stored, cx);
        self.tell_plugin(typed, cx);
        cx.notify();
    }

    fn tell_plugin(&mut self, delayed: bool, cx: &mut Context<Self>) {
        let generation = self.generation.get() + 1;
        self.generation.set(generation);
        let plugin = self.plugin.clone();
        if !delayed {
            self.plugins
                .update(cx, |store, cx| store.settings_changed(&plugin, cx));
            return;
        }
        // Detached: Settings may close before the pause is over, and the change must still reach
        // the plugin.
        let plugins = self.plugins.clone();
        let latest = self.generation.clone();
        cx.spawn(async move |_, cx| {
            cx.background_executor().timer(NOTIFY_DELAY).await;
            if latest.get() == generation {
                plugins
                    .update(cx, |store, cx| store.settings_changed(&plugin, cx))
                    .ok();
            }
        })
        .detach();
    }

    /// A field of the setting at `index` changed: its value is checked and saved.
    fn typed(&mut self, index: usize, cx: &mut Context<Self>) {
        let field = &self.fields[index];
        if let FieldState::Secret(secret) = &field.state {
            let text = secret.row.input.read(cx).text();
            return self.save_secret_later(index, text, cx);
        }
        let value = match (&field.spec.kind, &field.state) {
            (SettingKind::String, FieldState::Input(row)) => {
                Ok(Value::String(row.input.read(cx).text()))
            }
            (SettingKind::Integer { min, max }, FieldState::Input(row)) => {
                parse_integer(&row.input.read(cx).text(), *min, *max).map(Value::from)
            }
            (SettingKind::StringList, FieldState::List(rows)) => Ok(Value::Array(
                rows.iter()
                    .map(|row| row.input.read(cx).text())
                    .filter(|text| !text.is_empty())
                    .map(Value::String)
                    .collect(),
            )),
            (SettingKind::Text, FieldState::Lines(lines)) => {
                Ok(Value::String(lines.input.read(cx).text()))
            }
            (SettingKind::Records(fields), FieldState::Records(cards)) => {
                Ok(records_value(fields, cards, cx))
            }
            _ => return,
        };
        match value {
            Ok(value) => {
                self.fields[index].error = None;
                self.store(index, value, true, cx);
            }
            Err(error) => {
                self.fields[index].error = Some(error);
                cx.notify();
            }
        }
    }

    fn toggle(&mut self, index: usize, cx: &mut Context<Self>) {
        let on = self.value(&self.fields[index].spec, cx).as_bool() == Some(true);
        self.store(index, Value::Bool(!on), false, cx);
    }

    fn choose(&mut self, index: usize, option: String, cx: &mut Context<Self>) {
        self.store(index, Value::String(option), false, cx);
    }

    /// «+» of a list: an empty row, focused; it is saved once something is typed.
    fn add_row(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let row = self.row(index, "", cx);
        window.focus(&row.input.focus_handle(cx));
        if let FieldState::List(rows) = &mut self.fields[index].state {
            rows.push(row);
        }
        cx.notify();
    }

    /// «−» of a list row.
    fn remove_row(&mut self, index: usize, row: usize, cx: &mut Context<Self>) {
        if let FieldState::List(rows) = &mut self.fields[index].state
            && row < rows.len()
        {
            rows.remove(row);
        }
        self.typed(index, cx);
        // The notification of a removed row needn't wait: nothing is being typed.
        self.tell_plugin(false, cx);
    }

    /// Reset: the manifest's default, and its fields refilled.
    fn reset(&mut self, index: usize, cx: &mut Context<Self>) {
        let spec = self.fields[index].spec.clone();
        settings::set_plugin_value(&self.plugin, &spec.key, None, cx);
        let state = self.state_for(index, &spec, &spec.default, cx);
        self.fields[index].state = state;
        self.fields[index].error = None;
        self.fields[index].synced = spec.default.clone();
        self.tell_plugin(false, cx);
        cx.notify();
    }

    /// The store changed: values the plugin wrote (`settings.set`) refill their fields — unless the
    /// user is typing in one.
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

    fn sync(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.sync_blocks(cx);
        for index in 0..self.fields.len() {
            let field = &self.fields[index];
            if !field.spec.kind.has_value() {
                continue;
            }
            let value = self.value(&field.spec, cx);
            if value == field.synced {
                continue;
            }
            let typing = match &field.state {
                FieldState::Input(row) => row.input.focus_handle(cx).is_focused(window),
                FieldState::List(rows) => rows
                    .iter()
                    .any(|row| row.input.focus_handle(cx).is_focused(window)),
                FieldState::Lines(lines) => lines.input.focus_handle(cx).is_focused(window),
                FieldState::Records(cards) => cards.iter().any(|card| {
                    card.inputs
                        .iter()
                        .any(|input| input_focus(input, cx).is_some_and(|f| f.is_focused(window)))
                }),
                _ => false,
            };
            if typing {
                continue;
            }
            // Cards that were open stay open (by place).
            let open: Vec<bool> = match &field.state {
                FieldState::Records(cards) => cards.iter().map(|card| card.expanded).collect(),
                _ => Vec::new(),
            };
            let spec = field.spec.clone();
            let mut state = self.state_for(index, &spec, &value, cx);
            if let FieldState::Records(cards) = &mut state {
                for (card, expanded) in cards.iter_mut().zip(open) {
                    card.expanded = expanded;
                }
            }
            let field = &mut self.fields[index];
            field.state = state;
            field.error = None;
            field.synced = value;
        }
    }

    // --- Secrets, buttons, status lines (API 0.3) ---

    /// Whether the secrets of the page are saved: read in the background (a read may wait for
    /// another Flux writing them).
    fn read_secrets(&mut self, cx: &mut Context<Self>) {
        for index in 0..self.fields.len() {
            if !matches!(self.fields[index].state, FieldState::Secret(_)) {
                continue;
            }
            let plugin = self.plugin.to_string();
            let key = self.fields[index].spec.key.clone();
            let read =
                cx.background_spawn(async move { flux_plugin::plugin_secret(&plugin, &key) });
            cx.spawn(async move |this, cx| {
                let result = read.await;
                this.update(cx, |this, cx| {
                    let field = &mut this.fields[index];
                    if let FieldState::Secret(secret) = &mut field.state {
                        match result {
                            Ok(value) => secret.mark_saved(value.is_some(), cx),
                            Err(err) => field.error = Some(read_error(&err)),
                        }
                    }
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
    }

    /// Typed into a secret: once the typing stops, the text is saved (an emptied field keeps the
    /// saved value: Clear takes it away).
    fn save_secret_later(&mut self, index: usize, text: String, cx: &mut Context<Self>) {
        let FieldState::Secret(secret) = &self.fields[index].state else {
            return;
        };
        let generation = secret.generation.get() + 1;
        secret.generation.set(generation);
        if text.is_empty() {
            return;
        }
        let latest = secret.generation.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(NOTIFY_DELAY).await;
            if latest.get() == generation {
                this.update(cx, |this, cx| this.write_secret(index, Some(text), cx))
                    .ok();
            }
        })
        .detach();
    }

    /// Saves (or, none, removes) a secret in the background; then the plugin hears of the change.
    fn write_secret(&mut self, index: usize, value: Option<String>, cx: &mut Context<Self>) {
        let plugin = self.plugin.to_string();
        let key = self.fields[index].spec.key.clone();
        let saved = value.is_some();
        let write = cx.background_spawn(async move {
            flux_plugin::set_plugin_secret(&plugin, &key, value.as_deref())
        });
        cx.spawn(async move |this, cx| {
            let result = write.await;
            this.update(cx, |this, cx| {
                let field = &mut this.fields[index];
                match result {
                    Ok(()) => {
                        field.error = None;
                        if let FieldState::Secret(secret) = &mut field.state {
                            secret.mark_saved(saved, cx);
                        }
                        this.tell_plugin(false, cx);
                    }
                    Err(err) => field.error = Some(save_error(&err)),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Clear of a secret: removed, and the field emptied.
    fn clear_secret(&mut self, index: usize, cx: &mut Context<Self>) {
        if let FieldState::Secret(secret) = &self.fields[index].state {
            // A save still waiting for the typing to stop doesn't come after the removal.
            secret.generation.set(secret.generation.get() + 1);
            secret
                .row
                .input
                .update(cx, |input, cx| input.set_text("", cx));
        }
        self.write_secret(index, None, cx);
    }

    /// A button: runs the plugin's command, from Settings, with the button's argument.
    fn press(&mut self, index: usize, cx: &mut Context<Self>) {
        let SettingKind::Button { command, argument } = &self.fields[index].spec.kind else {
            return;
        };
        let origin = CommandOrigin::with_argument(CommandSource::Settings, argument.clone());
        let (plugin, command) = (self.plugin.clone(), command.clone());
        self.plugins.update(cx, |store, cx| {
            store.run_command(&plugin, &command, Some(&origin), cx)
        });
    }
}

// --- Text and records (API 0.3) ---

impl PluginSettingsPage {
    /// A multi-line field of the setting at `index`; its changes are saved.
    fn lines(&self, index: usize, text: &str, rows: usize, cx: &mut Context<Self>) -> Lines {
        let input = cx.new(|cx| {
            let mut input = PromptInput::new("", cx).max_rows(rows);
            input.set_text(text, cx);
            // A long prompt shows its beginning: the caret at the start (an empty replacement
            // puts it there).
            input.replace(0..0, "", cx);
            input
        });
        let subscription = cx.subscribe(&input, move |this, _, event: &PromptInputEvent, cx| {
            if matches!(event, PromptInputEvent::Changed) {
                this.typed(index, cx)
            }
        });
        Lines {
            input,
            _subscription: subscription,
        }
    }

    /// A record's card, its fields filled with the record's values — a field's default where the
    /// record lacks the key (or its value doesn't fit).
    fn record_card(
        &self,
        index: usize,
        fields: &[RecordField],
        record: &Value,
        expanded: bool,
        cx: &mut Context<Self>,
    ) -> RecordCard {
        let inputs = fields
            .iter()
            .map(|field| {
                let value = record
                    .get(&field.key)
                    .filter(|value| field.kind.fits(value))
                    .unwrap_or(&field.default);
                let text = value.as_str().unwrap_or("");
                match &field.kind {
                    RecordFieldKind::String => RecordInput::Line(self.row(index, text, cx)),
                    RecordFieldKind::Text => {
                        RecordInput::Lines(self.lines(index, text, RECORD_TEXT_ROWS, cx))
                    }
                    RecordFieldKind::Bool => RecordInput::Switch(value.as_bool() == Some(true)),
                    RecordFieldKind::Choice(_) | RecordFieldKind::Agent => {
                        RecordInput::Choice(text.to_string())
                    }
                }
            })
            .collect();
        let id = self.next_card.get();
        self.next_card.set(id + 1);
        RecordCard {
            id,
            inputs,
            expanded,
        }
    }

    /// Saves a `records` setting as its cards hold it, and tells the plugin at once.
    fn store_records(&mut self, index: usize, cx: &mut Context<Self>) {
        let field = &self.fields[index];
        let (SettingKind::Records(fields), FieldState::Records(cards)) =
            (&field.spec.kind, &field.state)
        else {
            return;
        };
        let value = records_value(fields, cards, cx);
        self.store(index, value, false, cx);
    }

    /// The cards of the `records` setting at `index`.
    fn cards_mut(&mut self, index: usize) -> Option<&mut Vec<RecordCard>> {
        match &mut self.fields.get_mut(index)?.state {
            FieldState::Records(cards) => Some(cards),
            _ => None,
        }
    }

    /// Add: a record of the fields' defaults at the end, open, its first text field with the
    /// keyboard.
    fn add_record(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let SettingKind::Records(fields) = self.fields[index].spec.kind.clone() else {
            return;
        };
        let card = self.record_card(index, &fields, &Value::Object(Map::new()), true, cx);
        if let Some(focus) = card.inputs.iter().find_map(|input| input_focus(input, cx)) {
            window.focus(&focus);
        }
        if let Some(cards) = self.cards_mut(index) {
            cards.push(card);
        }
        self.store_records(index, cx);
    }

    /// Remove of a card: asks first when something is typed in the record.
    fn remove_record(
        &mut self,
        index: usize,
        id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let field = &self.fields[index];
        let (SettingKind::Records(fields), FieldState::Records(cards)) =
            (&field.spec.kind, &field.state)
        else {
            return;
        };
        let Some(card) = cards.iter().find(|card| card.id == id) else {
            return;
        };
        if record_is_empty(card, cx) {
            return self.drop_record(index, id, cx);
        }
        let name = record_name(fields, card, cx).unwrap_or_else(|| tr("Untitled").to_string());
        let answer = Dialog::warning(trf("Remove “{0}”?", &[&name]))
            .message(tr(
                "Its fields go with it; Reset brings back the plugin's own list.",
            ))
            .danger(tr("Remove"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Some(0) {
                this.update(cx, |this, cx| this.drop_record(index, id, cx))
                    .ok();
            }
        })
        .detach();
    }

    fn drop_record(&mut self, index: usize, id: u64, cx: &mut Context<Self>) {
        if let Some(cards) = self.cards_mut(index) {
            cards.retain(|card| card.id != id);
        }
        self.store_records(index, cx);
    }

    /// Moves a card one place up (−1) or down (1).
    fn move_record(&mut self, index: usize, id: u64, delta: isize, cx: &mut Context<Self>) {
        let Some(cards) = self.cards_mut(index) else {
            return;
        };
        let Some(place) = cards.iter().position(|card| card.id == id) else {
            return;
        };
        let Some(target) = place
            .checked_add_signed(delta)
            .filter(|&target| target < cards.len())
        else {
            return;
        };
        cards.swap(place, target);
        self.store_records(index, cx);
    }

    fn toggle_card(&mut self, index: usize, id: u64, cx: &mut Context<Self>) {
        if let Some(card) = self
            .cards_mut(index)
            .and_then(|cards| cards.iter_mut().find(|card| card.id == id))
        {
            card.expanded = !card.expanded;
            let expanded = card.expanded;
            self.disclosure.toggled((index, id), expanded);
        }
        cx.notify();
    }

    /// A record's switch.
    fn toggle_record_switch(
        &mut self,
        index: usize,
        id: u64,
        field: usize,
        cx: &mut Context<Self>,
    ) {
        if let Some(RecordInput::Switch(on)) = self
            .cards_mut(index)
            .and_then(|cards| cards.iter_mut().find(|card| card.id == id))
            .and_then(|card| card.inputs.get_mut(field))
        {
            *on = !*on;
        }
        self.store_records(index, cx);
    }

    /// A record's choice.
    fn choose_record_option(
        &mut self,
        index: usize,
        id: u64,
        field: usize,
        option: String,
        cx: &mut Context<Self>,
    ) {
        if let Some(RecordInput::Choice(value)) = self
            .cards_mut(index)
            .and_then(|cards| cards.iter_mut().find(|card| card.id == id))
            .and_then(|card| card.inputs.get_mut(field))
        {
            *value = option;
        }
        self.store_records(index, cx);
    }

    /// The record whose field has the keyboard: (the setting, the card's id).
    fn focused_record(&self, window: &Window, cx: &App) -> Option<(usize, u64)> {
        self.fields.iter().enumerate().find_map(|(index, field)| {
            let FieldState::Records(cards) = &field.state else {
                return None;
            };
            cards
                .iter()
                .find(|card| {
                    card.inputs.iter().any(|input| {
                        input_focus(input, cx).is_some_and(|focus| focus.is_focused(window))
                    })
                })
                .map(|card| (index, card.id))
        })
    }

    /// The page's first `records` setting.
    fn first_records(&self) -> Option<usize> {
        self.fields
            .iter()
            .position(|field| matches!(field.state, FieldState::Records(_)))
    }

    /// The record an action is for: the one with the keyboard, else the last one of the page's
    /// first `records` setting.
    fn action_record(&self, window: &Window, cx: &App) -> Option<(usize, u64)> {
        self.focused_record(window, cx).or_else(|| {
            let index = self.first_records()?;
            match &self.fields[index].state {
                FieldState::Records(cards) => cards.last().map(|card| (index, card.id)),
                _ => None,
            }
        })
    }

    pub(in crate::plugins::ui::settings) fn add_record_action(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let index = self
            .focused_record(window, cx)
            .map(|(index, _)| index)
            .or_else(|| self.first_records());
        if let Some(index) = index {
            self.add_record(index, window, cx);
        }
    }

    pub(in crate::plugins::ui::settings) fn remove_record_action(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((index, id)) = self.action_record(window, cx) {
            self.remove_record(index, id, window, cx);
        }
    }

    pub(in crate::plugins::ui::settings) fn move_record_action(
        &mut self,
        delta: isize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((index, id)) = self.action_record(window, cx) {
            self.move_record(index, id, delta, cx);
        }
    }

    pub(in crate::plugins::ui::settings) fn toggle_record_action(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = self.focused_record(window, cx).or_else(|| {
            let index = self.first_records()?;
            match &self.fields[index].state {
                FieldState::Records(cards) => cards.first().map(|card| (index, card.id)),
                _ => None,
            }
        });
        if let Some((index, id)) = target {
            self.toggle_card(index, id, cx);
        }
    }

    /// The fields the keyboard goes through with ⇥, in the page's order (the open records').
    fn focusables(&self, cx: &App) -> Vec<FocusHandle> {
        let mut handles = Vec::new();
        for field in &self.fields {
            match &field.state {
                FieldState::Input(row) => handles.push(row.input.focus_handle(cx)),
                FieldState::List(rows) => {
                    handles.extend(rows.iter().map(|row| row.input.focus_handle(cx)))
                }
                FieldState::Secret(secret) => handles.push(secret.row.input.focus_handle(cx)),
                FieldState::Lines(lines) => handles.push(lines.input.focus_handle(cx)),
                FieldState::Records(cards) => {
                    for card in cards.iter().filter(|card| card.expanded) {
                        handles.extend(
                            card.inputs
                                .iter()
                                .filter_map(|input| input_focus(input, cx)),
                        );
                    }
                }
                FieldState::Plain => {}
            }
        }
        handles
    }

    /// ⇥ / ⇧⇥: the next or the previous field (round the end).
    pub(in crate::plugins::ui::settings) fn focus_step(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let handles = self.focusables(cx);
        if handles.is_empty() {
            return;
        }
        let count = handles.len();
        let next = match handles.iter().position(|focus| focus.is_focused(window)) {
            Some(at) if forward => (at + 1) % count,
            Some(at) => (at + count - 1) % count,
            None if forward => 0,
            None => count - 1,
        };
        window.focus(&handles[next]);
    }
}

// --- Drawing ---

impl PluginSettingsPage {
    fn render_field(&self, index: usize, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let field = &self.fields[index];
        let spec = &field.spec;
        match &spec.kind {
            SettingKind::Section => return self.render_section(index, ui, cx),
            SettingKind::Status => return self.render_status(index, ui, cx),
            _ => {}
        }
        let value = self.value(spec, cx);
        let changed = value != spec.default;
        let title = self.tr(&spec.title, cx);
        let description = spec.description.as_deref().map(|text| self.tr(text, cx));
        let reset = changed.then(|| {
            div()
                .id(SharedString::from(format!("plugin-setting-reset-{index}")))
                .flex_none()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.accent_text)
                .cursor_pointer()
                .hover(|style| style.underline())
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.reset(index, cx)))
                .child(tr("Reset"))
        });
        let caption = |reset| {
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().min_w_0().child(title.clone()))
                        .children(reset),
                )
                .children(description.clone().map(|text| {
                    div()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.dim)
                        .child(text)
                }))
        };
        let card = div()
            .id(SharedString::from(format!("plugin-setting-{index}")))
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .rounded(px(ui::RADIUS_MD))
            .border_1()
            .border_color(ui.island_border);
        match (&spec.kind, &field.state) {
            // A switch: the whole card toggles it, as the switches of the other pages.
            (SettingKind::Bool, _) => card
                .flex_row()
                .items_center()
                .gap_3()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle(index, cx)))
                .child(div().flex_1().min_w_0().child(caption(reset)))
                .child(ui::switch(
                    SharedString::from(format!("plugin-setting-switch-{index}")),
                    value.as_bool() == Some(true),
                    ui,
                ))
                .into_any_element(),
            (SettingKind::Choice(options), _) => {
                let current = value.as_str().unwrap_or_default().to_string();
                let rows = options.iter().enumerate().map(|(position, option)| {
                    let selected = option.value == current;
                    let chosen = option.value.clone();
                    div()
                        .id(SharedString::from(format!(
                            "plugin-setting-{index}-option-{position}"
                        )))
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .px_2()
                        .py_1()
                        .rounded(px(ui::RADIUS_SM))
                        .cursor_pointer()
                        .hover(move |style| style.bg(ui.hover))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.choose(index, chosen.clone(), cx)
                        }))
                        .child(ui::radio(
                            SharedString::from(format!("plugin-setting-{index}-radio-{position}")),
                            selected,
                            ui,
                        ))
                        .child(self.tr(&option.title, cx))
                });
                card.child(caption(reset))
                    .child(div().flex().flex_col().gap_0p5().children(rows))
                    .into_any_element()
            }
            (_, FieldState::Input(row)) => card
                .child(caption(reset))
                .child(row.input.clone())
                .children(field.error.clone().map(|error| fading_error(error, ui)))
                .into_any_element(),
            (_, FieldState::List(rows)) => card
                .child(caption(reset))
                .child(self.render_list(index, rows, window, cx))
                .into_any_element(),
            (_, FieldState::Secret(secret)) => card
                .child(caption(None))
                .child(self.render_secret(index, secret, ui, cx))
                .children(field.error.clone().map(|error| fading_error(error, ui)))
                .into_any_element(),
            (_, FieldState::Lines(lines)) => card
                .child(caption(reset))
                .child(render_lines(lines, window, cx))
                .into_any_element(),
            (_, FieldState::Records(cards)) => {
                let fields: &[RecordField] = match &spec.kind {
                    SettingKind::Records(fields) => fields,
                    _ => &[],
                };
                card.child(caption(reset))
                    .child(self.render_records(index, fields, cards, window, cx))
                    .into_any_element()
            }
            (_, FieldState::Plain) => card.child(caption(reset)).into_any_element(),
        }
    }

    /// The cards of a `records` setting and Add under them.
    fn render_records(
        &self,
        index: usize,
        fields: &[RecordField],
        cards: &[RecordCard],
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let ui = Theme::ui(cx);
        let count = cards.len();
        let cards: Vec<AnyElement> = cards
            .iter()
            .enumerate()
            .map(|(place, card)| self.render_record(index, fields, card, place, count, window, cx))
            .collect();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .children(cards)
            .when(count == 0, |list| {
                list.child(
                    div()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.dim)
                        .child(tr("The list is empty")),
                )
            })
            .child(
                div().flex().child(
                    ui::text_button(
                        SharedString::from(format!("plugin-setting-{index}-add")),
                        tr("Add"),
                        false,
                        ui,
                    )
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, window, cx| this.add_record(index, window, cx),
                    )),
                ),
            )
    }

    /// A record's card: the header (open / close, the name, what's switched on while it is
    /// closed, Move Up / Move Down / Remove) and, open, its fields.
    #[allow(clippy::too_many_arguments)]
    fn render_record(
        &self,
        index: usize,
        fields: &[RecordField],
        card: &RecordCard,
        place: usize,
        count: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let id = card.id;
        let name = record_name(fields, card, cx);
        let untitled = name.is_none();
        let title = name.unwrap_or_else(|| tr("Untitled").to_string());
        // Closed: what's switched on, and choices other than the first option.
        let summary: Vec<Div> = if card.expanded {
            Vec::new()
        } else {
            fields
                .iter()
                .zip(&card.inputs)
                .filter_map(|(field, input)| match (&field.kind, input) {
                    (RecordFieldKind::Bool, RecordInput::Switch(true)) => {
                        Some(ui::badge(self.tr(&field.title, cx), ui.accent_text))
                    }
                    (RecordFieldKind::Choice(options), RecordInput::Choice(value))
                        if options.first().is_some_and(|first| first.value != *value) =>
                    {
                        let option = options.iter().find(|option| option.value == *value)?;
                        Some(ui::badge(self.tr(&option.title, cx), ui.text_muted))
                    }
                    (RecordFieldKind::Agent, RecordInput::Choice(value)) if !value.is_empty() => {
                        let label = crate::base::agent_registry::descriptor(value, cx)
                            .map(|d| d.name)
                            .unwrap_or_else(|| value.clone());
                        Some(ui::badge(label, ui.text_muted))
                    }
                    _ => None,
                })
                .collect()
        };
        let toggle = div()
            .id(SharedString::from(format!(
                "plugin-record-{index}-{id}-toggle"
            )))
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap_1p5()
            .py_0p5()
            .cursor_pointer()
            .on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_card(index, id, cx)),
            )
            // It turns as the card opens and closes.
            .child(
                crate::base::icons::chevron(
                    self.disclosure.chevron(&(index, id), card.expanded, window),
                    ui.text_muted,
                )
                .size(px(12.)),
            )
            .child(
                div()
                    .flex_shrink()
                    .min_w_0()
                    .truncate()
                    .when(untitled, |name| name.text_color(ui.dim))
                    .child(title),
            )
            .children(summary.into_iter().map(|badge| badge.flex_none()));
        let button = |name: &str, icon: IconName, tooltip: &'static str, enabled: bool| {
            let button = ui::icon_button(
                SharedString::from(format!("plugin-record-{index}-{id}-{name}")),
                icon,
                ui,
            )
            .tooltip(ui::tooltip(tr(tooltip), None));
            ui::available(button, enabled)
        };
        let header = div()
            .flex()
            .items_center()
            .gap_1()
            .pl_2()
            .pr_1()
            .py_1()
            .child(toggle)
            .child(button("up", IconName::ArrowUp, "Move Up", place > 0).when(
                place > 0,
                |button| {
                    button.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.move_record(index, id, -1, cx)
                    }))
                },
            ))
            .child(
                button("down", IconName::ArrowDown, "Move Down", place + 1 < count).when(
                    place + 1 < count,
                    |button| {
                        button.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.move_record(index, id, 1, cx)
                        }))
                    },
                ),
            )
            .child(
                button("remove", IconName::Trash, "Remove", true).on_click(cx.listener(
                    move |this, _: &ClickEvent, window, cx| {
                        this.remove_record(index, id, window, cx)
                    },
                )),
            );
        div()
            .id(SharedString::from(format!("plugin-record-{index}-{id}")))
            .key_context(RECORD_CONTEXT)
            .flex()
            .flex_col()
            .rounded(px(ui::RADIUS_MD))
            .border_1()
            .border_color(ui.island_border)
            .child(header)
            .when(card.expanded, |record| {
                record.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2p5()
                        .px_3()
                        .pt_1()
                        .pb_3()
                        .children(fields.iter().zip(&card.inputs).enumerate().map(
                            |(position, (field, input))| {
                                self.render_record_field(
                                    index, id, position, field, input, window, cx,
                                )
                            },
                        )),
                )
            })
            .into_any_element()
    }

    /// A field of an open record: its label over a text field, or a checkbox, or the options.
    #[allow(clippy::too_many_arguments)]
    fn render_record_field(
        &self,
        index: usize,
        id: u64,
        position: usize,
        field: &RecordField,
        input: &RecordInput,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let label = self.tr(&field.title, cx);
        let caption = || {
            div()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(label.clone())
        };
        match (input, &field.kind) {
            (RecordInput::Line(row), _) => div()
                .flex()
                .flex_col()
                .gap_1()
                .child(caption())
                .child(row.input.clone())
                .into_any_element(),
            (RecordInput::Lines(lines), _) => div()
                .flex()
                .flex_col()
                .gap_1()
                .child(caption())
                .child(render_lines(lines, window, cx))
                .into_any_element(),
            (RecordInput::Switch(on), _) => div()
                .id(SharedString::from(format!(
                    "plugin-record-{index}-{id}-{position}"
                )))
                .flex()
                .items_center()
                .gap_2()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.toggle_record_switch(index, id, position, cx)
                }))
                .child(ui::checkbox(
                    SharedString::from(format!("plugin-record-{index}-{id}-{position}-check")),
                    if *on {
                        ui::CheckState::Checked
                    } else {
                        ui::CheckState::Unchecked
                    },
                    ui,
                ))
                .child(label.clone())
                .into_any_element(),
            (RecordInput::Choice(value), RecordFieldKind::Choice(options)) => {
                let options = options.iter().enumerate().map(|(option, choice)| {
                    let chosen = choice.value.clone();
                    div()
                        .id(SharedString::from(format!(
                            "plugin-record-{index}-{id}-{position}-option-{option}"
                        )))
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_1p5()
                        .py_0p5()
                        .rounded(px(ui::RADIUS_SM))
                        .cursor_pointer()
                        .hover(move |style| style.bg(ui.hover))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.choose_record_option(index, id, position, chosen.clone(), cx)
                        }))
                        .child(ui::radio(
                            SharedString::from(format!(
                                "plugin-record-{index}-{id}-{position}-radio-{option}"
                            )),
                            choice.value == *value,
                            ui,
                        ))
                        .child(self.tr(&choice.title, cx))
                });
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(caption())
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_x_3()
                            .gap_y_1()
                            .children(options),
                    )
                    .into_any_element()
            }
            (RecordInput::Choice(value), RecordFieldKind::Agent) => {
                let default_label = match crate::base::agent_registry::default_agent_name(cx) {
                    Some(name) => trf("Default ({0})", &[&name]),
                    None => tr("Default agent").to_string(),
                };
                let mut agent_options: Vec<(String, String)> = vec![(String::new(), default_label)];
                for factory in crate::base::agent_registry::all_factories(cx) {
                    let desc = factory.descriptor();
                    let id = desc.id.as_str();
                    // A turned-off agent stays choosable, but says so: actions pinned to it fail.
                    let label = if crate::base::agent_registry::agent_settings(id, cx).enabled {
                        desc.name.clone()
                    } else {
                        trf("{0} (turned off)", &[&desc.name])
                    };
                    agent_options.push((id.to_string(), label));
                }
                let options =
                    agent_options
                        .into_iter()
                        .enumerate()
                        .map(|(option, (opt_val, opt_label))| {
                            let chosen = opt_val.clone();
                            div()
                                .id(SharedString::from(format!(
                                    "plugin-record-{index}-{id}-{position}-agent-{option}"
                                )))
                                .flex()
                                .items_center()
                                .gap_2()
                                .px_1p5()
                                .py_0p5()
                                .rounded(px(ui::RADIUS_SM))
                                .cursor_pointer()
                                .hover(move |style| style.bg(ui.hover))
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    this.choose_record_option(
                                        index,
                                        id,
                                        position,
                                        chosen.clone(),
                                        cx,
                                    )
                                }))
                                .child(ui::radio(
                                    SharedString::from(format!(
                                        "plugin-record-{index}-{id}-{position}-agent-radio-{option}"
                                    )),
                                    opt_val == *value,
                                    ui,
                                ))
                                .child(opt_label)
                        });
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(caption())
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_x_3()
                            .gap_y_1()
                            .children(options),
                    )
                    .into_any_element()
            }
            (RecordInput::Choice(_), _) => div().into_any_element(),
        }
    }

    /// A heading over the settings that follow, with its description.
    fn render_section(&self, index: usize, ui: UiColors, cx: &App) -> AnyElement {
        let spec = &self.fields[index].spec;
        div()
            .flex()
            .flex_col()
            .gap_1()
            // A new group: the design system's 16–24 px between groups (the page's gap included).
            .when(index > 0, |section| section.pt_2())
            .child(ui::section_label(self.tr(&spec.title, cx), ui))
            .children(spec.description.as_deref().map(|text| {
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(self.tr(text, cx))
            }))
            .into_any_element()
    }

    /// The plugin's line: its text in its tone, a pulsing dot while it works; until it writes one,
    /// the manifest's text.
    fn render_status(&self, index: usize, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        self.render_status_with(index, &[], ui, cx)
    }

    /// A status line with the buttons next to it in the manifest (Sign In / Sign Out after the
    /// account's line, Check Connection before the connection's): one card, the buttons on the
    /// right, as JetBrains' settings put an account and its actions on one line.
    fn render_status_with(
        &self,
        index: usize,
        buttons: &[usize],
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let spec = &self.fields[index].spec;
        let status = self
            .plugins
            .read(cx)
            .setting_status(&self.plugin, &spec.key)
            .cloned()
            .unwrap_or_else(|| SettingStatus {
                text: spec
                    .default
                    .as_str()
                    .map(|text| self.tr(text, cx))
                    .unwrap_or_default(),
                tone: Tone::Muted,
                busy: false,
            });
        let title = self.tr(&spec.title, cx);
        // A new status fades in, its color gliding to the new tone ("Checking…" → "Connected").
        let text = SharedString::from(status.text);
        let line = div()
            .flex()
            .items_center()
            .gap_2()
            .min_w_0()
            .when(status.busy, |line| line.child(busy_dot(index, ui)))
            .child(motion::Appear::fade().apply(text.clone(), div().min_w_0().child(text)))
            .with_transition(
                ("plugin-setting-tone", index),
                tone_color(status.tone, ui),
                crate::base::motion::FADE,
                |line, color| line.text_color(color),
            );
        let actions = (!buttons.is_empty()).then(|| self.render_buttons(buttons, false, cx));
        div()
            .id(SharedString::from(format!("plugin-setting-{index}")))
            .px_3()
            .min_h(px(44.))
            .py_2()
            .flex()
            .items_center()
            .gap_3()
            .rounded(px(ui::RADIUS_MD))
            .border_1()
            .border_color(ui.island_border)
            .when(!title.is_empty(), |card| {
                card.child(div().flex_none().text_color(ui.text_muted).child(title))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .when(actions.is_none(), |line_box| line_box.justify_end())
                    .child(line),
            )
            .children(actions.map(|actions| div().flex_none().child(actions)))
            .into_any_element()
    }

    /// A secret's masked field: "Saved" while it is empty and a value is there; Clear takes the
    /// value away.
    fn render_secret(
        &self,
        index: usize,
        secret: &Secret,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let typed = !secret.row.input.read(cx).is_empty();
        let hint = match secret.saved {
            _ if typed => None,
            Some(true) => Some((tr("Saved"), true)),
            Some(false) => None,
            None => Some((tr("Reading…"), false)),
        };
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .child(div().flex_1().min_w_0().child(secret.row.input.clone()))
                    .when(secret.saved == Some(true) || typed, |row| {
                        row.child(
                            ui::text_button(
                                SharedString::from(format!("plugin-setting-{index}-clear")),
                                tr("Clear"),
                                false,
                                ui,
                            )
                            .on_click(cx.listener(
                                move |this, _: &ClickEvent, _, cx| this.clear_secret(index, cx),
                            )),
                        )
                    }),
            )
            .children(hint.map(|(hint, saved)| {
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .when(saved, |line| {
                        line.child(icons::icon(IconName::CheckCircle, ui.success).size(px(12.)))
                    })
                    .child(hint)
            }))
    }

    /// Buttons that follow one another share a line: "Sign In…", "Sign Out".
    /// Buttons in a line: on their own (`wrap` — a line that doesn't fit goes on), or in a status
    /// line's card, where they stay on one line at its end.
    fn render_buttons(&self, indices: &[usize], wrap: bool, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let store = self.plugins.read(cx);
        let buttons: Vec<AnyElement> = indices
            .iter()
            .map(|&index| {
                let spec = &self.fields[index].spec;
                let enabled = match &spec.kind {
                    SettingKind::Button { command, .. } => {
                        store.command_enabled(&self.plugin, command)
                    }
                    _ => false,
                };
                ui::available(
                    ui::text_button(
                        SharedString::from(format!("plugin-setting-{index}")),
                        self.tr(&spec.title, cx),
                        false,
                        ui,
                    )
                    .h(px(28.))
                    .px(px(12.)),
                    enabled,
                )
                .when(enabled, |button| {
                    button.on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| this.press(index, cx)),
                    )
                })
                .when_some(spec.description.as_deref(), |button, text| {
                    button.tooltip(ui::tooltip(self.tr(text, cx), None))
                })
                .into_any_element()
            })
            .collect();
        div()
            .flex()
            .when(wrap, |line| line.flex_wrap())
            .items_center()
            .gap_2()
            .children(buttons)
            .into_any_element()
    }

    /// A list of strings: a field per row with «−», and «+ Add» under them (the list editor of
    /// JetBrains IDEs).
    fn render_list(
        &self,
        index: usize,
        rows: &[Row],
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let ui = Theme::ui(cx);
        let _ = window;
        let fields = rows.iter().enumerate().map(|(position, row)| {
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .child(div().flex_1().min_w_0().child(row.input.clone()))
                .child(
                    ui::icon_button(
                        SharedString::from(format!("plugin-setting-{index}-remove-{position}")),
                        IconName::Minus,
                        ui,
                    )
                    .tooltip(ui::tooltip(tr("Remove"), None))
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| this.remove_row(index, position, cx),
                    )),
                )
        });
        div()
            .flex()
            .flex_col()
            .gap_1p5()
            .children(fields)
            .when(rows.is_empty(), |list| {
                list.child(
                    div()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.dim)
                        .child(tr("The list is empty")),
                )
            })
            .child(
                div().flex().child(
                    ui::text_button(
                        SharedString::from(format!("plugin-setting-{index}-add")),
                        tr("Add"),
                        false,
                        ui,
                    )
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, window, cx| this.add_row(index, window, cx),
                    )),
                ),
            )
    }
    /// A `write` tool's confirmation switch (kept by Flux, not the plugin).
    fn set_tool_confirm(&mut self, tool: &str, confirm: bool, cx: &mut Context<Self>) {
        settings::set_confirm_plugin_tool(&self.plugin, tool, confirm, cx);
        cx.notify();
    }

    /// Flux's own section for a plugin's `write` agent tools: one switch per tool, asking for
    /// confirmation in the chat by default.
    fn render_tool_confirmations(
        &self,
        has_above: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(entry) = &self.entry else {
            return Vec::new();
        };
        let write_tools: Vec<_> = entry
            .manifest
            .tools
            .iter()
            .filter(|tool| tool.write)
            .collect();
        if write_tools.is_empty() {
            return Vec::new();
        }
        let mut out: Vec<AnyElement> = Vec::with_capacity(write_tools.len() + 1);
        out.push(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .when(has_above, |section| section.pt_2())
                .child(ui::section_label(tr("Agent tools"), ui))
                .child(
                    div()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.dim)
                        .child(tr(
                            "Ask for confirmation in the chat before the agent performs an action.",
                        )),
                )
                .into_any_element(),
        );
        for (idx, tool) in write_tools.into_iter().enumerate() {
            let confirm = settings::confirm_plugin_tool(&self.plugin, &tool.name, cx);
            let title = self.tr(&tool.title, cx);
            let name_for_toggle = tool.name.clone();
            let name_for_reset = tool.name.clone();
            let reset = (!confirm).then(|| {
                div()
                    .id(SharedString::from(format!("plugin-tool-reset-{idx}")))
                    .flex_none()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.accent_text)
                    .cursor_pointer()
                    .hover(|style| style.underline())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.set_tool_confirm(&name_for_reset, true, cx);
                    }))
                    .child(tr("Reset"))
            });
            let subtitle = if confirm {
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(tr("Ask before acting"))
            } else {
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.warning)
                    .child(tr("Runs without confirmation"))
            };
            let caption = div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().min_w_0().child(title))
                        .children(reset),
                )
                .child(subtitle);
            out.push(
                div()
                    .id(SharedString::from(format!("plugin-tool-confirm-{idx}")))
                    .p_3()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .rounded(px(ui::RADIUS_MD))
                    .border_1()
                    .border_color(ui.island_border)
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.set_tool_confirm(&name_for_toggle, !confirm, cx);
                    }))
                    .child(div().flex_1().min_w_0().child(caption))
                    .child(ui::switch(
                        SharedString::from(format!("plugin-tool-confirm-switch-{idx}")),
                        confirm,
                        ui,
                    ))
                    .into_any_element(),
            );
        }
        out
    }
}

impl Render for PluginSettingsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let name = match &self.entry {
            Some(entry) => self.tr(&entry.manifest.name, cx),
            None => self.plugin.to_string(),
        };
        // The manifest's description says what the plugin is (a client of a service says whose
        // API it works through — FluxGram must, by Telegram's terms).
        let description = self
            .entry
            .as_ref()
            .map(|entry| entry.manifest.description.trim())
            .filter(|text| !text.is_empty())
            .map(|text| self.tr(text, cx));
        // Buttons that follow one another share a line; next to a status line (just before or
        // just after it) they join its card.
        let is_button = |fields: &[Field], index: usize| {
            matches!(fields[index].spec.kind, SettingKind::Button { .. })
        };
        let is_status = |fields: &[Field], index: usize| {
            fields
                .get(index)
                .is_some_and(|field| field.spec.kind == SettingKind::Status)
        };
        let mut fields: Vec<AnyElement> = Vec::new();
        let mut index = 0;
        while index < self.fields.len() {
            if is_button(&self.fields, index) {
                let start = index;
                while index < self.fields.len() && is_button(&self.fields, index) {
                    index += 1;
                }
                let buttons: Vec<usize> = (start..index).collect();
                if is_status(&self.fields, index) {
                    fields.push(self.render_status_with(index, &buttons, ui, cx));
                    index += 1;
                } else {
                    fields.push(self.render_buttons(&buttons, true, cx));
                }
            } else if is_status(&self.fields, index) {
                let status = index;
                index += 1;
                let start = index;
                while index < self.fields.len() && is_button(&self.fields, index) {
                    index += 1;
                }
                let buttons: Vec<usize> = (start..index).collect();
                fields.push(self.render_status_with(status, &buttons, ui, cx));
            } else {
                fields.push(self.render_field(index, window, cx));
                index += 1;
            }
        }
        let blocks = self.blocks(cx);
        let has_blocks = !blocks.is_empty();
        let tool_confirmations =
            self.render_tool_confirmations(!fields.is_empty() || has_blocks, ui, cx);
        let page = cx.entity().downgrade();
        let handle = window.window_handle();
        OPEN_PAGE.with(|open| *open.borrow_mut() = Some((page, handle)));
        div()
            .key_context(PAGE_CONTEXT)
            .on_action(
                cx.listener(|this, _: &NextField, window, cx| this.focus_step(true, window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &PreviousField, window, cx| {
                    this.focus_step(false, window, cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &AddRecord, window, cx| this.add_record_action(window, cx)),
            )
            .on_action(cx.listener(|this, _: &RemoveRecord, window, cx| {
                this.remove_record_action(window, cx)
            }))
            .on_action(cx.listener(|this, _: &MoveRecordUp, window, cx| {
                this.move_record_action(-1, window, cx)
            }))
            .on_action(cx.listener(|this, _: &MoveRecordDown, window, cx| {
                this.move_record_action(1, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ToggleRecord, window, cx| {
                this.toggle_record_action(window, cx)
            }))
            .flex()
            .flex_col()
            .gap_3()
            .child(header(&name, description.as_deref(), ui))
            // The plugin's blocks (API 0.5): a heading as a section's, the view at its height.
            .children(blocks.into_iter().map(|(_, title, view)| {
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .pb_2()
                    .child(ui::section_label(title, ui))
                    .child(view)
            }))
            .when(
                fields.is_empty() && !has_blocks && tool_confirmations.is_empty(),
                |page| {
                    page.child(
                        div()
                            .text_color(ui.dim)
                            .child(tr("The plugin has no settings.")),
                    )
                },
            )
            .children(fields)
            .children(tool_confirmations)
    }
}
