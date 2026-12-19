use serde_json::Value;

use crate::model::graph::ProjectRouteRule;

impl ProjectRouteRule {
    pub fn matches(&self, payload: &Value) -> bool {
        let Some(value) = crate::template::lookup_path(payload, &self.field) else {
            return false;
        };
        match value {
            Value::String(s) => s.eq_ignore_ascii_case(&self.equals),
            Value::Array(items) => items.iter().any(|item| {
                item.as_str()
                    .is_some_and(|s| s.eq_ignore_ascii_case(&self.equals))
            }),
            _ => false,
        }
    }
}
