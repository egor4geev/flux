//! A `records` setting as it is drawn: a row per record, its fields under the open one, Add below.

use flux_plugin::manifest::{RecordField, RecordFieldKind, SettingSpec};
use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Div, SharedString, Stateful, Window, div, px};
use serde_json::Value;

use crate::base::components as ui;
use crate::base::icons::{self, IconName};
use crate::base::params::{Choice, Control, Item, Param, ParamRow, card, place};
use crate::base::settings;
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::tr;
use crate::model::settings::{
    agent_options, choose, record_value, save_setting, setting_id, with_field,
};
use crate::ui::settings::implementations::records::record_name;
use crate::ui::settings::{
    MoveRecordDown, MoveRecordUp, PluginSettingsPage, RECORD_CONTEXT, RemoveRecord, ToggleRecord,
};

/// The padding of a row of Settings, and how far an open record's fields stand to the right of it.
const PADDING: f32 = 14.;

const INDENT: f32 = 20.;

impl PluginSettingsPage {
    /// The card of the setting; `named` — with its name, hint and Reset in the first row.
    pub(super) fn records(
        &mut self,
        spec: &SettingSpec,
        fields: &[RecordField],
        param: Param,
        named: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let list = self.list(spec, cx);
        self.follow_records(spec, &list, cx);
        let records: Vec<Value> = list.as_array().cloned().unwrap_or_default();
        let mut rows: Vec<Item> = Vec::new();
        if named {
            rows.push(ParamRow::new(param).into());
        }
        for (at, record) in records.iter().enumerate() {
            let row = self.record(spec, fields, record, at, records.len(), window, cx);
            rows.push(row.into());
        }
        let add = {
            let spec = spec.clone();
            ui::text_button(
                SharedString::from(format!("plugin-records-add-{}", spec.key)),
                tr("Add"),
                false,
                ui,
            )
            .on_click(cx.listener(move |this, _, window, cx| this.add_record(&spec, window, cx)))
        };
        let last = div()
            .px(px(PADDING))
            .py(px(8.))
            .flex()
            .items_center()
            .gap_3()
            .child(add)
            .when(records.is_empty(), |row| {
                row.child(
                    div()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.text_muted)
                        .child(tr("The list is empty")),
                )
            });
        rows.push(last.into_any_element().into());
        let id = setting_id(&self.plugin, &spec.key);
        div()
            .relative()
            .w_full()
            // A named row is a place itself.
            .when(!named, |list| list.child(place(id)))
            .child(card(rows, ui))
            .into_any_element()
    }

    /// A record: its header and, open, its fields.
    #[allow(clippy::too_many_arguments)]
    fn record(
        &mut self,
        spec: &SettingSpec,
        fields: &[RecordField],
        record: &Value,
        at: usize,
        count: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let card = &self.cards[&spec.key][at];
        let (id, expanded) = (card.id, card.expanded);
        let header = self.record_header(spec, fields, record, at, count, window, cx);
        let rows: Vec<AnyElement> = if expanded {
            fields
                .iter()
                .map(|field| {
                    let param = self.record_param(spec, field, record, at, id, cx);
                    let row = ParamRow::new(param);
                    // A record's texts are prompts and names: each over the whole width.
                    match field.kind {
                        RecordFieldKind::String => row.wide().into_any_element(),
                        _ => row.into_any_element(),
                    }
                })
                .collect()
        } else {
            Vec::new()
        };
        let act = |spec: &SettingSpec| spec.clone();
        let (up, down, remove, toggle) = (act(spec), act(spec), act(spec), act(spec));
        div()
            .id(("plugin-record", id))
            .key_context(RECORD_CONTEXT)
            .w_full()
            .on_action(cx.listener(move |this, _: &MoveRecordUp, _, cx| {
                this.move_record(&up, id, -1, cx);
            }))
            .on_action(cx.listener(move |this, _: &MoveRecordDown, _, cx| {
                this.move_record(&down, id, 1, cx);
            }))
            .on_action(cx.listener(move |this, _: &RemoveRecord, window, cx| {
                this.remove_record(&remove, id, window, cx);
            }))
            .on_action(cx.listener(move |this, _: &ToggleRecord, _, cx| {
                this.toggle_card(&toggle, id, cx);
            }))
            .child(header)
            .when(!rows.is_empty(), |record| {
                record.child(
                    div()
                        .w_full()
                        .pl(px(INDENT))
                        .pb(px(8.))
                        .flex()
                        .flex_col()
                        .children(rows),
                )
            })
            .into_any_element()
    }

    /// Open or close, the name, what is chosen in it while it is closed; Move Up, Move Down, Remove.
    #[allow(clippy::too_many_arguments)]
    fn record_header(
        &mut self,
        spec: &SettingSpec,
        fields: &[RecordField],
        record: &Value,
        at: usize,
        count: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let ui = Theme::ui(cx);
        let card = &self.cards[&spec.key][at];
        let (id, expanded, focus) = (card.id, card.expanded, card.focus.clone());
        let name = record_name(fields, record);
        let untitled = name.is_none();
        let summary = (!expanded).then(|| self.record_summary(fields, record, cx));
        let toggled = spec.clone();
        let focused = focus.is_focused(window);
        let toggle = div()
            .id(("plugin-record-toggle", id))
            .track_focus(&focus)
            .flex_1()
            .min_w_0()
            .min_h(px(46.))
            .pl(px(PADDING))
            .py(px(7.))
            .flex()
            .items_center()
            .gap(px(8.))
            .cursor_pointer()
            .when(focused, |row| row.bg(ui.accent_soft))
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_card(&toggled, id, cx)))
            // It turns as the card opens and closes.
            .child(
                icons::chevron(
                    self.disclosure.chevron(&id, expanded, window),
                    ui.text_muted,
                )
                .size(px(12.)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .when(untitled, |name| name.text_color(ui.dim))
                            .child(name.unwrap_or_else(|| tr("Untitled").to_string())),
                    )
                    .children(summary.filter(|text| !text.is_empty()).map(|text| {
                        div()
                            .truncate()
                            .text_size(px(11.5))
                            .text_color(ui.text_muted)
                            .child(text)
                    })),
            );
        let (up, down, remove) = (spec.clone(), spec.clone(), spec.clone());
        let button = |name, icon, tip, enabled| {
            ui::available(record_button(id, name, icon, tip, ui), enabled)
        };
        div()
            .w_full()
            .flex()
            .items_center()
            .gap_1()
            .pr(px(8.))
            .child(toggle)
            .child(
                button("up", IconName::ArrowUp, "Move Up", at > 0).when(at > 0, |button| {
                    button.on_click(
                        cx.listener(move |this, _, _, cx| this.move_record(&up, id, -1, cx)),
                    )
                }),
            )
            .child(
                button("down", IconName::ArrowDown, "Move Down", at + 1 < count).when(
                    at + 1 < count,
                    |button| {
                        button.on_click(
                            cx.listener(move |this, _, _, cx| this.move_record(&down, id, 1, cx)),
                        )
                    },
                ),
            )
            .child(button("remove", IconName::Trash, "Remove", true).on_click(
                cx.listener(move |this, _, window, cx| this.remove_record(&remove, id, window, cx)),
            ))
    }

    /// What's switched on, the agent, and choices other than the first option.
    fn record_summary(&self, fields: &[RecordField], record: &Value, cx: &App) -> String {
        let told = fields.iter().filter_map(|field| {
            let value = record_value(field, record);
            match &field.kind {
                RecordFieldKind::Bool if value == true => {
                    Some(self.tr(&field.title, cx).to_string())
                }
                RecordFieldKind::Choice(options) => {
                    let at = options.iter().position(|option| *value == *option.value)?;
                    (at > 0).then(|| self.tr(&options[at].title, cx).to_string())
                }
                RecordFieldKind::Agent => {
                    let id = value.as_str().filter(|id| !id.is_empty())?;
                    let known = crate::base::agent_registry::descriptor(id, cx);
                    Some(known.map_or_else(|| id.to_string(), |agent| agent.name))
                }
                _ => None,
            }
        });
        told.collect::<Vec<_>>().join(" · ")
    }

    /// A field of a record as a row of Settings; it is no parameter of its own: nothing to go back to.
    fn record_param(
        &self,
        spec: &SettingSpec,
        field: &RecordField,
        record: &Value,
        at: usize,
        card: u64,
        cx: &App,
    ) -> Param {
        let text = SharedString::default;
        let control = match &field.kind {
            RecordFieldKind::String => Control::Text {
                placeholder: text(),
                code: false,
            },
            RecordFieldKind::Text => Control::Area {
                placeholder: text(),
                code: false,
            },
            RecordFieldKind::Bool => Control::Switch,
            RecordFieldKind::Choice(options) => choose(
                options
                    .iter()
                    .map(|option| Choice::new(option.value.clone(), self.tr(&option.title, cx)))
                    .collect(),
            ),
            RecordFieldKind::Agent => Control::Select(
                agent_options(cx)
                    .into_iter()
                    .map(|(id, name)| Choice::new(id, name))
                    .collect(),
            ),
        };
        let (plugin, plugins) = (self.plugin.clone(), self.plugins.downgrade());
        let (spec_set, key, seen) = (spec.clone(), field.key.clone(), record.clone());
        let mut param = Param::new(
            self.record_field_id(spec, card, &field.key),
            self.tr(&field.title, cx),
            control,
            record_value(field, record).clone(),
            Value::Null,
            move |value, _, cx| {
                let values = settings::plugin_values(&plugin, cx);
                let list = values.get(&spec_set.key).unwrap_or(&spec_set.default);
                if let Some(list) = with_field(list, at, &seen, &key, value) {
                    save_setting(&plugin, &spec_set, list, &plugins, cx);
                }
            },
        );
        param.default = None;
        param
    }
}

fn record_button(
    id: u64,
    name: &str,
    icon: IconName,
    tip: &'static str,
    ui: UiColors,
) -> Stateful<Div> {
    ui::icon_button(
        SharedString::from(format!("plugin-record-{id}-{name}")),
        icon,
        ui,
    )
    .tooltip(ui::tooltip(tr(tip), None))
}
