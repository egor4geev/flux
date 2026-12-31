use crate::api::*;
use serde_json::Value;

pub(crate) fn list(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}
pub(crate) fn short(value: &Value) -> String {
    limit(value.as_str().unwrap_or_default(), 1024)
}
pub(crate) fn limit(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.into();
    }
    format!("{}…", &text[..text.floor_char_boundary(max - 3)])
}
pub(crate) fn optional(value: &Value) -> Option<String> {
    value.as_str().map(|s| limit(s, 8192))
}
pub(crate) fn reason(message: &Value) -> String {
    let error = &message["body"]["error"];
    let Some(format) = error["format"].as_str() else {
        return optional(&message["message"]).unwrap_or_else(|| "Request refused".into());
    };
    let mut text = String::new();
    let mut rest = format;
    while let Some((before, after)) = rest.split_once('{')
        && let Some((name, tail)) = after.split_once('}')
    {
        text.push_str(before);
        if let Some(value) = error["variables"][name].as_str() {
            text.push_str(value)
        } else {
            text.push_str(&format!("{{{name}}}"))
        }
        rest = tail;
        if text.len() > 8192 {
            break;
        }
    }
    text.push_str(rest);
    limit(&text, 8192)
}

pub(crate) fn capabilities(body: &Value) -> Capabilities {
    Capabilities {
        conditions: body["supportsConditionalBreakpoints"] == true,
        hits: body["supportsHitConditionalBreakpoints"] == true,
        messages: body["supportsLogPoints"] == true,
        set_variable: body["supportsSetVariable"] == true,
        exceptions: list(&body["exceptionBreakpointFilters"])
            .iter()
            .map(|item| ExceptionFilter {
                id: short(&item["filter"]),
                label: short(&item["label"]),
                on: item["default"] == true,
            })
            .collect(),
    }
}

pub(crate) fn place(item: &Value) -> Option<Place> {
    if item["source"]["sourceReference"]
        .as_i64()
        .is_some_and(|id| id > 0)
    {
        return None;
    }
    let path = item["source"]["path"]
        .as_str()
        .filter(|s| std::path::Path::new(s).is_absolute())?;
    Some(Place {
        path: path.into(),
        line: item["line"].as_u64()?.saturating_sub(1) as usize,
        column: item["column"]
            .as_u64()
            .unwrap_or_default()
            .saturating_sub(1) as usize,
    })
}
pub(crate) fn frame(item: &Value, id: FrameId) -> StackFrame {
    let source = &item["source"];
    let subtle = |v: &Value| {
        matches!(
            v["presentationHint"].as_str(),
            Some("subtle" | "deemphasize")
        )
    };
    let path = source["path"]
        .as_str()
        .unwrap_or_default()
        .replace('\\', "/")
        .to_lowercase();
    let location = place(item);
    let library = location.is_none()
        || subtle(item)
        || subtle(source)
        || [
            "node_modules/",
            "site-packages/",
            ".cargo/registry/",
            "rustc/",
            "goroot/",
            "/usr/lib/",
        ]
        .iter()
        .any(|dir| path.contains(dir))
        || std::env::var_os("GOROOT").is_some_and(|root| {
            !root.is_empty()
                && std::path::Path::new(&path)
                    .starts_with(root.to_string_lossy().replace('\\', "/").to_lowercase())
        });
    StackFrame {
        id,
        name: short(&item["name"]),
        source: if location.is_none() {
            optional(&source["path"])
                .filter(|s| !s.is_empty())
                .or_else(|| optional(&source["name"]))
        } else {
            optional(&source["name"])
        },
        place: location,
        library,
        label: item["presentationHint"] == "label",
    }
}
pub(crate) fn variable(item: &Value, children: Option<VariablesRef>) -> Variable {
    let hint = &item["presentationHint"];
    Variable {
        name: short(&item["name"]),
        value: optional(&item["value"]).unwrap_or_default(),
        type_name: optional(&item["type"]),
        children,
        indexed: item["indexedVariables"].as_u64().map(|n| n as usize),
        expression: optional(&item["evaluateName"]),
        lazy: hint["lazy"] == true,
        internal: matches!(
            hint["kind"].as_str(),
            Some("method" | "virtual" | "baseClass")
        ) || hint["visibility"] == "internal"
            || list(&hint["attributes"]).iter().any(|a| a == "static"),
    }
}
pub(crate) fn scope(item: &Value, variables: VariablesRef) -> Scope {
    let name = short(&item["name"]);
    let kind = match item["presentationHint"]
        .as_str()
        .unwrap_or(&name)
        .to_ascii_lowercase()
        .as_str()
    {
        "local" | "locals" => ScopeKind::Locals,
        "arguments" => ScopeKind::Arguments,
        "registers" => ScopeKind::Registers,
        _ => ScopeKind::Other,
    };
    Scope {
        name,
        kind,
        variables,
        costly: kind == ScopeKind::Registers || item["expensive"] == true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn library_locations_and_unicode_limits() {
        for path in [
            "/usr/lib/foo",
            r"C:\code\node_modules\x.js",
            "/p/site-packages/a.py",
            "/p/.cargo/registry/a.rs",
            "/rustc/src/lib.rs",
            "/GOROOT/src/net.go",
            "",
        ] {
            let item = json!({"name":"Я".repeat(900),"source":{"path":path},"line":3,"column":2});
            let decoded = frame(&item, FrameId(4));
            assert!(decoded.library);
            assert!(decoded.name.ends_with('…') && decoded.name.len() <= 1024);
            if !std::path::Path::new(path).is_absolute() {
                assert!(decoded.place.is_none())
            } else {
                assert_eq!(decoded.place.unwrap().column, 1)
            }
        }
        let item = json!({"source":{"path":"/p/src/app.rs","presentationHint":"deemphasize"}});
        assert!(frame(&item, FrameId(0)).library);
    }

    #[test]
    fn refusal_keeps_unknown_variables_and_falls_back_to_message() {
        assert_eq!(reason(&json!({"message":"denied"})), "denied");
        let body = json!({"error":{"format":"{file} {line} {file}","variables":{"file":"a.py"}}});
        assert_eq!(reason(&json!({"body":body})), "a.py {line} a.py");
    }
}
#[cfg(test)]
mod sources {
    use super::*;
    use serde_json::json;
    #[test]
    fn virtual_sources_never_open_files() {
        for source in [
            json!({"path":"<node_internals>/timers"}),
            json!({"path":std::env::temp_dir(),"sourceReference":2}),
        ] {
            let item = json!({"name":"timer","line":3,"column":1,"source":source});
            let f = frame(&item, FrameId(5));
            assert!(f.place.is_none() && f.library);
            assert_eq!(f.source.as_deref(), source["path"].as_str())
        }
    }
    #[test]
    fn native_scopes() {
        assert_eq!(
            scope(&json!({"name":"Local"}), VariablesRef(1)).kind,
            ScopeKind::Locals
        );
        assert!(
            scope(
                &json!({"name":"Registers","expensive":false}),
                VariablesRef(1)
            )
            .costly
        );
    }
}
