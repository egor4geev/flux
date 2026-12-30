use gpui::prelude::*;
use gpui::{Context, Entity, Subscription};

use crate::base::input::{InputEvent, TextInput};
use crate::i18n::tr;
use crate::run::model::toolbar::{ConfigForm, EnvField};
use crate::run::ui::toolbar::structs::config_fields::ConfigFields;
use crate::run::ui::toolbar::structs::env_row_inputs::EnvRowInputs;
use crate::run::ui::toolbar::structs::run_config_modal::RunConfigModal;

type Modal<'a> = Context<'a, RunConfigModal>;

impl ConfigFields {
    pub(in crate::run::ui::toolbar) fn new(form: &ConfigForm, cx: &mut Modal) -> Self {
        let name = cx.new(|cx| TextInput::new(tr("Configuration name"), cx).in_dialog());
        let command = code_field("cargo run", cx);
        let cwd = code_field("${projectRoot}", cx);
        let pre_launch = code_field(tr("Optional build command"), cx);
        let texts = [
            (&name, &form.name),
            (&command, &form.command),
            (&cwd, &form.cwd),
            (&pre_launch, &form.pre_launch),
        ];
        let subscriptions = texts.map(|(input, text)| filled(input, text, cx)).into();
        let mut fields = Self {
            name,
            command,
            cwd,
            pre_launch,
            env: Vec::new(),
            kind: form.kind,
            _subscriptions: subscriptions,
        };
        for row in &form.env {
            fields.add_variable(row, cx);
        }
        fields
    }

    /// One more row of the variables.
    pub(in crate::run::ui::toolbar) fn add_variable(&mut self, row: &EnvField, cx: &mut Modal) {
        let key = code_field(tr("Key"), cx);
        let value = code_field(tr("Value"), cx);
        self._subscriptions.push(filled(&key, &row.key, cx));
        self._subscriptions.push(filled(&value, &row.value, cx));
        self.env.push(EnvRowInputs {
            key,
            value,
            origin: row.origin,
        });
    }

    /// What the fields say now.
    pub(in crate::run::ui::toolbar) fn form(&self, cx: &Modal) -> ConfigForm {
        let text = |input: &Entity<TextInput>| input.read(cx).text();
        let env = self.env.iter().map(|row| EnvField {
            key: text(&row.key),
            value: text(&row.value),
            origin: row.origin,
        });
        ConfigForm {
            name: text(&self.name),
            kind: self.kind,
            command: text(&self.command),
            cwd: text(&self.cwd),
            pre_launch: text(&self.pre_launch),
            env: env.collect(),
        }
    }

    /// Nothing can be typed while the file is being written, or can't be read.
    pub(in crate::run::ui::toolbar) fn lock(&self, locked: bool, cx: &mut Modal) {
        let env = self.env.iter().flat_map(|row| [&row.key, &row.value]);
        let texts = [&self.name, &self.command, &self.cwd, &self.pre_launch];
        for input in texts.into_iter().chain(env) {
            input.update(cx, |input, cx| input.set_locked(locked, cx));
        }
    }
}

fn code_field(placeholder: &'static str, cx: &mut Modal) -> Entity<TextInput> {
    cx.new(|cx| TextInput::new(placeholder, cx).code().in_dialog())
}

/// Puts `text` into the field; what is typed there from now on is a change.
fn filled(input: &Entity<TextInput>, text: &str, cx: &mut Modal) -> Subscription {
    input.update(cx, |input, cx| input.begin_with(text, cx));
    cx.subscribe(input, |this, _, _: &InputEvent, cx| this.edited(cx))
}
