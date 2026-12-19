use serde_json::Value;

use crate::api::RecordField;
use crate::model::manifest::{
    ManifestError, RawSetting, SettingKind, SettingSpec, records_fit, toml_to_json,
};

impl RawSetting {
    pub(in crate::model::manifest) fn check(self) -> Result<SettingSpec, ManifestError> {
        let key = self.key;
        let wrong = |expected: &str| {
            Err(ManifestError(format!(
                "setting \"{key}\": the default must be {expected}"
            )))
        };
        let default = self.default.map(toml_to_json);
        let (kind, default) = match self.kind.as_str() {
            "bool" => match default {
                None => (SettingKind::Bool, Value::Bool(false)),
                Some(value @ Value::Bool(_)) => (SettingKind::Bool, value),
                Some(_) => return wrong("true or false"),
            },
            "string" => match default {
                None => (SettingKind::String, Value::String(String::new())),
                Some(value @ Value::String(_)) => (SettingKind::String, value),
                Some(_) => return wrong("a string"),
            },
            "integer" => {
                let kind = SettingKind::Integer {
                    min: self.min,
                    max: self.max,
                };
                match default {
                    None => (kind, Value::from(self.min.unwrap_or(0).max(0))),
                    Some(value) if value.is_i64() => (kind, value),
                    Some(_) => return wrong("an integer"),
                }
            }
            "choice" => {
                if self.options.is_empty() {
                    return Err(ManifestError(format!(
                        "setting \"{key}\": a choice needs options"
                    )));
                }
                let first = Value::String(self.options[0].value.clone());
                match default {
                    None => (SettingKind::Choice(self.options), first),
                    Some(Value::String(value))
                        if self.options.iter().any(|option| option.value == value) =>
                    {
                        (SettingKind::Choice(self.options), Value::String(value))
                    }
                    Some(_) => return wrong("one of the options' values"),
                }
            }
            "string-list" => match default {
                None => (SettingKind::StringList, Value::Array(Vec::new())),
                Some(Value::Array(items)) if items.iter().all(Value::is_string) => {
                    (SettingKind::StringList, Value::Array(items))
                }
                Some(_) => return wrong("a list of strings"),
            },
            "secret" => match default {
                None => (SettingKind::Secret, Value::Null),
                Some(_) => {
                    return Err(ManifestError(format!(
                        "setting \"{key}\": a secret has no default"
                    )));
                }
            },
            "button" => match self.command {
                Some(command) => (
                    SettingKind::Button {
                        command,
                        argument: self.argument,
                    },
                    Value::Null,
                ),
                None => {
                    return Err(ManifestError(format!(
                        "setting \"{key}\": a button needs a command"
                    )));
                }
            },
            "status" => match default {
                None => (SettingKind::Status, Value::String(String::new())),
                Some(value @ Value::String(_)) => (SettingKind::Status, value),
                Some(_) => return wrong("a string"),
            },
            "section" => (SettingKind::Section, Value::Null),
            "text" => match default {
                None => (SettingKind::Text, Value::String(String::new())),
                Some(value @ Value::String(_)) => (SettingKind::Text, value),
                Some(_) => return wrong("a string"),
            },
            "records" => {
                if self.fields.is_empty() {
                    return Err(ManifestError(format!(
                        "setting \"{key}\": records need fields"
                    )));
                }
                let mut fields = Vec::new();
                for field in self.fields {
                    let field = field.check(&key)?;
                    if fields
                        .iter()
                        .any(|known: &RecordField| known.key == field.key)
                    {
                        return Err(ManifestError(format!(
                            "setting \"{key}\": the field \"{}\" is there twice",
                            field.key
                        )));
                    }
                    fields.push(field);
                }
                let default = default.unwrap_or(Value::Array(Vec::new()));
                if !records_fit(&fields, &default) {
                    return wrong("a list of records of the fields");
                }
                (SettingKind::Records(fields), default)
            }
            other => {
                return Err(ManifestError(format!(
                    "setting \"{key}\": unknown type \"{other}\" (bool, string, integer, choice, \
                     string-list, text, records, secret, button, status, section)"
                )));
            }
        };
        Ok(SettingSpec {
            key,
            title: self.title,
            description: self.description,
            kind,
            default,
        })
    }
}
