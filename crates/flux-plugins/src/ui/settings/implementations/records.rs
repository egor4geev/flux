//! The changes of a `records` setting made on the page.

use flux_plugin::manifest::{RecordField, RecordFieldKind, SettingKind, SettingSpec};
use gpui::{App, Context, Window};
use serde_json::Value;

use crate::base::dialog::Dialog;
use crate::base::params::lead_to;
use crate::base::settings;
use crate::i18n::{tr, trf};
use crate::model::settings::{
    is_empty, moved, record_rows, record_title, record_value, save_setting, setting_id, with_new,
    without,
};
use crate::ui::settings::{PluginSettingsPage, RecordCard};

/// A record's name: its first line field's text; none while it is empty.
pub(super) fn record_name(fields: &[RecordField], record: &Value) -> Option<String> {
    let field = fields
        .iter()
        .find(|field| field.kind == RecordFieldKind::String)?;
    record_title(record_value(field, record))
}

impl PluginSettingsPage {
    /// The setting's list as it is now.
    pub(super) fn list(&self, spec: &SettingSpec, cx: &App) -> Value {
        settings::plugin_values(&self.plugin, cx)
            .get(&spec.key)
            .cloned()
            .unwrap_or_else(|| spec.default.clone())
    }

    /// The place of a field of a record's card: links and the keyboard find it by this.
    pub(super) fn record_field_id(&self, spec: &SettingSpec, card: u64, field: &str) -> String {
        format!("{}#{card}.{field}", setting_id(&self.plugin, &spec.key))
    }

    /// The cards are as many as the records: the plugin may have written another list.
    pub(super) fn follow_records(&mut self, spec: &SettingSpec, list: &Value, cx: &mut App) {
        let (records, expanded) = record_rows(list);
        let first = !self.cards.contains_key(&spec.key);
        let cards = self.cards.entry(spec.key.clone()).or_default();
        cards.truncate(records.len());
        while cards.len() < records.len() {
            cards.push(RecordCard {
                id: self.next_card,
                expanded: first && expanded,
                focus: cx.focus_handle().tab_index(0).tab_stop(true),
            });
            self.next_card += 1;
        }
    }

    pub(super) fn save_list(&mut self, spec: &SettingSpec, list: Value, cx: &mut Context<Self>) {
        // Later: the store is told, and the page follows it.
        let (plugin, spec) = (self.plugin.clone(), spec.clone());
        let plugins = self.plugins.downgrade();
        cx.defer(move |cx| save_setting(&plugin, &spec, list, &plugins, cx));
        cx.notify();
    }

    /// Where the card is among the setting's.
    fn place(&self, spec: &SettingSpec, id: u64) -> Option<usize> {
        self.cards
            .get(&spec.key)?
            .iter()
            .position(|card| card.id == id)
    }

    /// Add: a record of the fields' defaults at the end, open, its first text field with the
    /// keyboard.
    pub(super) fn add_record(
        &mut self,
        spec: &SettingSpec,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let SettingKind::Records(fields) = &spec.kind else {
            return;
        };
        let list = with_new(&self.list(spec, cx), fields);
        self.follow_records(spec, &list, cx);
        let Some(card) = self
            .cards
            .get_mut(&spec.key)
            .and_then(|cards| cards.last_mut())
        else {
            return;
        };
        card.expanded = true;
        let id = card.id;
        let text = fields
            .iter()
            .find(|field| matches!(field.kind, RecordFieldKind::String | RecordFieldKind::Text));
        if let Some(field) = text {
            let place = self.record_field_id(spec, id, &field.key);
            lead_to(place, &self.scroll, window, cx);
        }
        self.save_list(spec, list, cx);
    }

    /// Remove of a card: asks first when something is typed in the record.
    pub(super) fn remove_record(
        &mut self,
        spec: &SettingSpec,
        id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let SettingKind::Records(fields) = &spec.kind else {
            return;
        };
        let list = self.list(spec, cx);
        let Some(record) = self.place(spec, id).and_then(|at| list.get(at)) else {
            return;
        };
        if is_empty(record, fields) {
            return self.drop_record(spec, id, cx);
        }
        let name = record_name(fields, record).unwrap_or_else(|| tr("Untitled").to_string());
        let answer = Dialog::warning(trf("Remove “{0}”?", &[&name]))
            .message(tr(
                "Its fields go with it; Reset brings back the plugin's own list.",
            ))
            .danger(tr("Remove"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        let spec = spec.clone();
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Some(0) {
                this.update(cx, |this, cx| this.drop_record(&spec, id, cx))
                    .ok();
            }
        })
        .detach();
    }

    fn drop_record(&mut self, spec: &SettingSpec, id: u64, cx: &mut Context<Self>) {
        let Some(at) = self.place(spec, id) else {
            return;
        };
        if let Some(list) = without(&self.list(spec, cx), at) {
            if let Some(cards) = self.cards.get_mut(&spec.key) {
                cards.remove(at);
            }
            self.save_list(spec, list, cx);
        }
    }

    /// Moves a card one place up (−1) or down (1).
    pub(super) fn move_record(
        &mut self,
        spec: &SettingSpec,
        id: u64,
        delta: isize,
        cx: &mut Context<Self>,
    ) {
        let Some(at) = self.place(spec, id) else {
            return;
        };
        if let Some(list) = moved(&self.list(spec, cx), at, delta) {
            if let Some(cards) = self.cards.get_mut(&spec.key) {
                cards.swap(at, at.saturating_add_signed(delta));
            }
            self.save_list(spec, list, cx);
        }
    }

    pub(super) fn toggle_card(&mut self, spec: &SettingSpec, id: u64, cx: &mut Context<Self>) {
        let cards = self.cards.get_mut(&spec.key);
        if let Some(card) = cards.and_then(|cards| cards.iter_mut().find(|card| card.id == id)) {
            card.expanded = !card.expanded;
            let expanded = card.expanded;
            self.disclosure.toggled(id, expanded);
        }
        cx.notify();
    }

    /// The page's first `records` setting and its cards' ids.
    fn first_records(&self, cx: &App) -> Option<(SettingSpec, Vec<u64>)> {
        let spec = self
            .specs(cx)
            .into_iter()
            .find(|spec| matches!(spec.kind, SettingKind::Records(_)))?;
        let cards = self.cards.get(&spec.key);
        let ids = cards.into_iter().flatten().map(|card| card.id).collect();
        Some((spec, ids))
    }

    pub(in crate::ui::settings) fn add_record_action(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((spec, _)) = self.first_records(cx) {
            self.add_record(&spec, window, cx);
        }
    }

    pub(in crate::ui::settings) fn remove_record_action(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((spec, ids)) = self.first_records(cx)
            && let Some(&id) = ids.last()
        {
            self.remove_record(&spec, id, window, cx);
        }
    }

    pub(in crate::ui::settings) fn move_record_action(
        &mut self,
        delta: isize,
        cx: &mut Context<Self>,
    ) {
        if let Some((spec, ids)) = self.first_records(cx)
            && let Some(&id) = ids.last()
        {
            self.move_record(&spec, id, delta, cx);
        }
    }

    pub(in crate::ui::settings) fn toggle_record_action(&mut self, cx: &mut Context<Self>) {
        if let Some((spec, ids)) = self.first_records(cx)
            && let Some(&id) = ids.first()
        {
            self.toggle_card(&spec, id, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_record_is_named_by_its_first_line_field() {
        let field = |key: &str, kind| RecordField {
            key: key.into(),
            title: key.into(),
            kind,
            default: json!(""),
        };
        let fields = [
            field("prompt", RecordFieldKind::Text),
            field("name", RecordFieldKind::String),
        ];
        let record = json!({"prompt": "Do it", "name": " Take \n"});
        assert_eq!(record_name(&fields, &record).as_deref(), Some("Take"));
        assert_eq!(record_name(&fields, &json!({"prompt": "Do it"})), None);
    }
}
