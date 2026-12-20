use gpui::App;
use serde_json::{Map, Value};

use crate::flows::model::editor::parse_param_value;
use crate::flows::ui::editor::ParamEditorField;

pub(in crate::flows::ui) fn collect_params_json(params: &[ParamEditorField], cx: &App) -> Value {
    let mut map = Map::new();
    for param in params {
        let raw = param.input.read(cx).text();
        if raw == param.initial_text
            && let Some(orig) = &param.original
        {
            map.insert(param.name.clone(), orig.clone());
            continue;
        }
        if raw.trim().is_empty() && !param.required {
            continue;
        }
        map.insert(param.name.clone(), parse_param_value(&raw, param.kind));
    }
    Value::Object(map)
}
