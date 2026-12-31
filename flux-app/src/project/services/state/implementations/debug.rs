//! What a project keeps about its debugging, in its entry of the file.

use std::path::PathBuf;

use flux_dap::{Breakpoint, BreakpointDetails, BreakpointId};
use serde_json::{Map, Value, json};

use crate::debug::api::SavedDebug;

/// The breakpoints and whether they are muted, the watches, the exceptions to stop at; what isn't
/// any of these is left out.
pub(in crate::project::services::state::implementations) fn parse_debug(
    value: &Value,
) -> SavedDebug {
    let breakpoints = value["breakpoints"].as_array().into_iter().flatten();
    let texts = |list: &Value| -> Vec<String> {
        let texts = list.as_array().into_iter().flatten();
        texts
            .filter_map(|it| it.as_str().map(str::to_string))
            .collect()
    };
    let exceptions = value["exceptions"].as_object().into_iter().flatten();
    SavedDebug {
        breakpoints: breakpoints.filter_map(parse_breakpoint).collect(),
        muted: value["muted"].as_bool().unwrap_or(false),
        watches: texts(&value["watches"]),
        exceptions: exceptions
            .filter(|(_, chosen)| chosen.is_array())
            .map(|(adapter, chosen)| (adapter.clone(), texts(chosen)))
            .collect(),
    }
}

fn parse_breakpoint(value: &Value) -> Option<Breakpoint> {
    let path = PathBuf::from(value["path"].as_str()?);
    let text = |key: &str| value[key].as_str().map(str::to_string);
    path.is_absolute().then_some(Breakpoint {
        // The store numbers them.
        id: BreakpointId(0),
        path,
        line: usize::try_from(value["line"].as_u64()?).ok()?,
        enabled: value["enabled"].as_bool().unwrap_or(true),
        details: BreakpointDetails {
            condition: text("condition"),
            hits: text("hits"),
            message: text("message"),
        },
    })
}

/// `{"breakpoints": [{"path": "/a.py", "line": 4, "condition": "x > 1"}], "muted": true}`; none —
/// there is nothing to keep.
pub(in crate::project::services::state::implementations) fn debug_json(
    debug: &SavedDebug,
) -> Value {
    if *debug == SavedDebug::default() {
        return Value::Null;
    }
    let breakpoints: Vec<Value> = debug.breakpoints.iter().map(breakpoint_json).collect();
    let mut value = json!({ "breakpoints": breakpoints, "muted": debug.muted });
    if !debug.watches.is_empty() {
        value["watches"] = json!(debug.watches);
    }
    if !debug.exceptions.is_empty() {
        value["exceptions"] = json!(debug.exceptions);
    }
    value
}

fn breakpoint_json(breakpoint: &Breakpoint) -> Value {
    let mut value = Map::new();
    let path = breakpoint.path.to_string_lossy();
    value.insert("path".into(), json!(path));
    value.insert("line".into(), json!(breakpoint.line));
    if !breakpoint.enabled {
        value.insert("enabled".into(), json!(false));
    }
    let details = &breakpoint.details;
    for (key, text) in [
        ("condition", &details.condition),
        ("hits", &details.hits),
        ("message", &details.message),
    ] {
        if let Some(text) = text {
            value.insert(key.into(), json!(text));
        }
    }
    Value::Object(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breakpoints_round_trip_and_broken_ones_are_left_out() {
        let path = std::env::temp_dir().join("a.py");
        let breakpoint = |line, enabled, details| Breakpoint {
            id: BreakpointId(0),
            path: path.clone(),
            line,
            enabled,
            details,
        };
        let conditional = BreakpointDetails {
            condition: Some("total > 3".into()),
            message: Some("{total}".into()),
            ..Default::default()
        };
        let saved = SavedDebug {
            breakpoints: vec![
                breakpoint(4, true, BreakpointDetails::default()),
                breakpoint(9, false, conditional),
            ],
            muted: true,
            watches: vec!["total > 3".into(), "list[0]".into()],
            exceptions: [
                ("debugpy".into(), vec!["raised".into()]),
                ("js-debug".into(), Vec::new()),
            ]
            .into(),
        };
        let mut value = debug_json(&saved);
        assert_eq!(parse_debug(&value), saved);
        let list = value["breakpoints"].as_array_mut().unwrap();
        list.push(json!({ "path": "relative.py", "line": 1 }));
        list.push(json!({ "path": path, "line": -1 }));
        list.push(json!("a.py:3"));
        value["watches"].as_array_mut().unwrap().push(json!(5));
        value["exceptions"]["delve"] = json!("all");
        assert_eq!(parse_debug(&value), saved);
    }

    #[test]
    fn what_was_kept_before_the_sessions_is_read() {
        let old = parse_debug(&json!({ "breakpoints": [], "muted": true }));
        assert!(old.muted && old.watches.is_empty() && old.exceptions.is_empty());
    }

    #[test]
    fn a_project_without_breakpoints_keeps_nothing() {
        assert_eq!(debug_json(&SavedDebug::default()), Value::Null);
        assert_eq!(parse_debug(&Value::Null), SavedDebug::default());
    }
}
