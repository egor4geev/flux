use flux_flow::Condition;
use gpui::Context;
use gpui::prelude::*;
use serde_json::{Map, Value};

use crate::ui::editor::{
    ConditionCombinator, ConditionOpChoice, ConditionRuleEditor, FlowsView, ParamEditorField,
    collect_params_json, format_param_value, parse_leaf_conditions, parse_single_leaf_condition,
};
use crate::view::catalog::{self, SchemaValueKind, load_trigger_schema_properties};
use flux_base::i18n::tr;
use flux_base::input::{InputEvent, TextInput};

impl FlowsView {
    pub(in crate::ui) fn build_schema_param_editors(
        &self,
        mut props: Vec<catalog::SchemaProperty>,
        current_args: &Value,
        cx: &mut Context<Self>,
    ) -> Vec<ParamEditorField> {
        // Also surface any extra keys already present in `arguments_template` when schema exists
        // so user-authored keys are never hidden, dropped, or coerced to strings.
        if !props.is_empty()
            && let Some(obj) = current_args.as_object()
        {
            for (key, val) in obj {
                if !props.iter().any(|p| p.name == *key) {
                    let kind = match val {
                        Value::Bool(_) => SchemaValueKind::Boolean,
                        Value::Number(n) if n.is_i64() || n.is_u64() => SchemaValueKind::Integer,
                        Value::Number(_) => SchemaValueKind::Number,
                        Value::Array(_) | Value::Object(_) => SchemaValueKind::Json,
                        _ => SchemaValueKind::String,
                    };
                    props.push(catalog::SchemaProperty {
                        name: key.clone(),
                        title: String::new(),
                        description: String::new(),
                        kind,
                        required: false,
                        enum_values: Vec::new(),
                    });
                }
            }
        }
        props
            .into_iter()
            .map(|prop| {
                let original = current_args
                    .as_object()
                    .and_then(|m| m.get(&prop.name))
                    .cloned();
                let current_val = original
                    .as_ref()
                    .map(format_param_value)
                    .unwrap_or_default();
                let placeholder = prop.name.clone();
                let input = cx.new(|cx| {
                    let mut ti = TextInput::new(placeholder, cx);
                    ti.set_text(&current_val, cx);
                    ti
                });
                let sub = cx.subscribe(&input, |this, _, _: &InputEvent, cx| {
                    this.on_form_edited(cx);
                });
                ParamEditorField {
                    name: prop.name,
                    description: prop.description,
                    kind: prop.kind,
                    required: prop.required,
                    input,
                    original,
                    initial_text: current_val,
                    _sub: sub,
                }
            })
            .collect()
    }

    pub(in crate::ui) fn reload_trigger_schema_params(&mut self, cx: &mut Context<Self>) {
        let current = if !self.trigger_params.is_empty() {
            collect_params_json(&self.trigger_params, cx)
        } else {
            serde_json::from_str::<Value>(self.trigger_settings_json_input.read(cx).text().trim())
                .unwrap_or(Value::Object(Map::new()))
        };
        let props =
            load_trigger_schema_properties(&self.form_trigger_plugin, &self.form_trigger_id, cx);
        self.trigger_params = self.build_schema_param_editors(props, &current, cx);
        self.trigger_last_focused_param = None;
    }

    pub(in crate::ui) fn toggle_action_raw_json_mode(&mut self, cx: &mut Context<Self>) {
        if !self.action_raw_json_mode {
            // Sync field inputs -> raw JSON text before showing raw mode.
            let val = collect_params_json(&self.action_params, cx);
            let s = serde_json::to_string(&val).unwrap_or_else(|_| "{}".into());
            self.loading_form = true;
            self.action_raw_json_input
                .update(cx, |inp, cx| inp.set_text(&s, cx));
            self.loading_form = false;
            self.action_raw_json_mode = true;
        } else {
            // Sync raw JSON text -> field inputs if valid JSON.
            let txt = self.action_raw_json_input.read(cx).text();
            if let Ok(val) = serde_json::from_str::<Value>(txt.trim())
                && let Some(obj) = val.as_object()
            {
                self.loading_form = true;
                for param in &self.action_params {
                    let s = obj
                        .get(&param.name)
                        .map(format_param_value)
                        .unwrap_or_default();
                    param.input.update(cx, |inp, cx| inp.set_text(&s, cx));
                }
                self.loading_form = false;
            }
            self.action_raw_json_mode = false;
        }
        cx.notify();
    }

    // --- Guard Condition Editor Helpers ---

    pub(super) fn new_condition_rule(
        &self,
        field: &str,
        op: ConditionOpChoice,
        value: &str,
        original: Option<Condition>,
        cx: &mut Context<Self>,
    ) -> ConditionRuleEditor {
        let field_input = cx.new(|cx| {
            let mut ti = TextInput::new("trigger.text", cx);
            ti.set_text(field, cx);
            ti
        });
        let value_input = cx.new(|cx| {
            let mut ti = TextInput::new(tr("Value…"), cx);
            ti.set_text(value, cx);
            ti
        });
        let s1 = cx.subscribe(&field_input, |this, _, _: &InputEvent, cx| {
            this.on_form_edited(cx);
        });
        let s2 = cx.subscribe(&value_input, |this, _, _: &InputEvent, cx| {
            this.on_form_edited(cx);
        });
        ConditionRuleEditor {
            field_input,
            op,
            value_input,
            original,
            initial_field: field.to_string(),
            initial_op: op,
            initial_value: value.to_string(),
            _subs: vec![s1, s2],
        }
    }

    pub(super) fn load_condition_into_editors(
        &mut self,
        condition: Option<&Condition>,
        cx: &mut Context<Self>,
    ) {
        self.cond_rules.clear();
        let Some(cond) = condition else {
            self.cond_mode = ConditionCombinator::None;
            return;
        };
        match cond {
            Condition::All { conditions } => {
                if let Some(parsed) = parse_leaf_conditions(conditions) {
                    self.cond_mode = ConditionCombinator::All;
                    for ((f, op, v), orig) in parsed.into_iter().zip(conditions.iter()) {
                        self.cond_rules.push(self.new_condition_rule(
                            &f,
                            op,
                            &v,
                            Some(orig.clone()),
                            cx,
                        ));
                    }
                } else {
                    self.cond_mode = ConditionCombinator::CustomPreserved(cond.clone());
                }
            }
            Condition::Any { conditions } => {
                if let Some(parsed) = parse_leaf_conditions(conditions) {
                    self.cond_mode = ConditionCombinator::Any;
                    for ((f, op, v), orig) in parsed.into_iter().zip(conditions.iter()) {
                        self.cond_rules.push(self.new_condition_rule(
                            &f,
                            op,
                            &v,
                            Some(orig.clone()),
                            cx,
                        ));
                    }
                } else {
                    self.cond_mode = ConditionCombinator::CustomPreserved(cond.clone());
                }
            }
            single => {
                if let Some((f, op, v)) = parse_single_leaf_condition(single) {
                    self.cond_mode = ConditionCombinator::All;
                    self.cond_rules.push(self.new_condition_rule(
                        &f,
                        op,
                        &v,
                        Some(single.clone()),
                        cx,
                    ));
                } else {
                    self.cond_mode = ConditionCombinator::CustomPreserved(cond.clone());
                }
            }
        }
    }

    pub(in crate::ui) fn set_condition_combinator(
        &mut self,
        mode: ConditionCombinator,
        cx: &mut Context<Self>,
    ) {
        self.cond_mode = mode;
        match self.cond_mode {
            ConditionCombinator::None => self.cond_rules.clear(),
            ConditionCombinator::All | ConditionCombinator::Any => {
                if self.cond_rules.is_empty() {
                    let rule = self.new_condition_rule(
                        "trigger.text",
                        ConditionOpChoice::Contains,
                        "",
                        None,
                        cx,
                    );
                    self.cond_rules.push(rule);
                }
            }
            ConditionCombinator::CustomPreserved(_) => {}
        }
        self.on_form_edited(cx);
    }

    pub(in crate::ui) fn add_condition_rule(&mut self, cx: &mut Context<Self>) {
        if self.cond_rules.len() >= 6 {
            return;
        }
        let rule =
            self.new_condition_rule("trigger.text", ConditionOpChoice::Contains, "", None, cx);
        self.cond_rules.push(rule);
        self.on_form_edited(cx);
    }

    pub(in crate::ui) fn remove_condition_rule(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx < self.cond_rules.len() {
            self.cond_rules.remove(idx);
            if self.cond_rules.is_empty() {
                self.cond_mode = ConditionCombinator::None;
            }
            self.on_form_edited(cx);
        }
    }

    // --- Agent Branches Helpers ---

    pub(in crate::ui) fn add_agent_branch(&mut self, raw: &str, cx: &mut Context<Self>) {
        let clean: String = raw
            .trim()
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
            .flat_map(char::to_lowercase)
            .collect();
        if clean.is_empty() {
            if !raw.trim().is_empty() {
                self.show_notice(
                    tr("Branch name may only contain letters, digits, '-' or '_'"),
                    true,
                    cx,
                );
            }
            return;
        }
        if self.form_branches.contains(&clean) {
            self.show_notice(tr("This branch already exists"), true, cx);
            return;
        }
        self.form_branches.push(clean.clone());
        if self.form_branches.len() == 1 {
            self.form_default_port = clean;
        }
        self.loading_form = true;
        self.branch_add_input.update(cx, |i, cx| i.set_text("", cx));
        self.loading_form = false;
        self.on_form_edited(cx);
    }

    pub(in crate::ui) fn remove_agent_branch(&mut self, branch: &str, cx: &mut Context<Self>) {
        self.form_branches.retain(|b| b != branch);
        if self.form_branches.is_empty() {
            self.form_default_port = "done".to_string();
        } else if !self.form_branches.contains(&self.form_default_port) {
            self.form_default_port = self.form_branches[0].clone();
        }
        self.on_form_edited(cx);
    }

    pub(in crate::ui) fn move_agent_up(&mut self, index: usize, cx: &mut Context<Self>) {
        if index > 0 && index < self.form_agents.len() {
            self.form_agents.swap(index - 1, index);
            self.on_form_edited(cx);
        }
    }
}
