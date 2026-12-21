use serde_json::Value;

use crate::api::RecordField;
use crate::model::manifest::{ManifestError, RawRecordField, RecordFieldKind, toml_to_json};

impl RawRecordField {
    pub(in crate::model::manifest) fn check(
        self,
        setting: &str,
    ) -> Result<RecordField, ManifestError> {
        let key = self.key;
        let error = |message: String| {
            ManifestError(format!("setting \"{setting}\", field \"{key}\": {message}"))
        };
        let kind = match self.kind.as_str() {
            "string" => RecordFieldKind::String,
            "text" => RecordFieldKind::Text,
            "bool" => RecordFieldKind::Bool,
            "agent" => RecordFieldKind::Agent,
            "choice" if self.options.is_empty() => {
                return Err(error("a choice needs options".into()));
            }
            "choice" => RecordFieldKind::Choice(self.options),
            other => {
                return Err(error(format!(
                    "unknown type \"{other}\" (string, text, bool, choice, agent)"
                )));
            }
        };
        let default = match (self.default.map(toml_to_json), &kind) {
            (Some(value), kind) if kind.fits(&value) => value,
            (Some(_), _) => return Err(error("the default doesn't fit the type".into())),
            (None, RecordFieldKind::Bool) => Value::Bool(false),
            (None, RecordFieldKind::Choice(options)) => Value::String(options[0].value.clone()),
            (None, _) => Value::String(String::new()),
        };
        Ok(RecordField {
            key,
            title: self.title,
            kind,
            default,
        })
    }
}
