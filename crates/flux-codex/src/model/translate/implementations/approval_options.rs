//! The answers an approval offers: the accept decision, the options of a command, the
//! description of the requested permissions.

use std::collections::HashMap;

use flux_agent::{PermissionOption, PermissionOptionKind};
use serde_json::{Value, json};

pub(in crate::model::translate) fn pick_accept_decision(available: Option<&Vec<Value>>) -> Value {
    if let Some(list) = available {
        if list.iter().any(|v| v.as_str() == Some("accept")) {
            return json!("accept");
        }
        if let Some(first_accept) = list
            .iter()
            .find(|v| v.as_str().is_some_and(|s| s.starts_with("accept")))
        {
            return first_accept.clone();
        }
    }
    json!("accept")
}

pub(in crate::model::translate) fn build_command_options(
    available: Option<&Vec<Value>>,
) -> (Vec<PermissionOption>, HashMap<String, Value>, bool) {
    let mut options = Vec::new();
    let mut map = HashMap::new();
    let mut has_cancel = false;

    let Some(list) = available.filter(|l| !l.is_empty()) else {
        map.insert("accept".into(), json!("accept"));
        map.insert("decline".into(), json!("decline"));
        options.push(PermissionOption {
            option_id: "accept".into(),
            name: "Allow".into(),
            kind: PermissionOptionKind::AllowOnce,
        });
        options.push(PermissionOption {
            option_id: "decline".into(),
            name: "Deny".into(),
            kind: PermissionOptionKind::RejectOnce,
        });
        return (options, map, true);
    };

    for (idx, decision) in list.iter().enumerate() {
        if let Some(s) = decision.as_str() {
            let (name, kind) = match s {
                "accept" => ("Allow", PermissionOptionKind::AllowOnce),
                "acceptForSession" => ("Allow for session", PermissionOptionKind::AllowAlways),
                "decline" => ("Deny", PermissionOptionKind::RejectOnce),
                "cancel" => {
                    has_cancel = true;
                    ("Cancel turn", PermissionOptionKind::RejectOnce)
                }
                other => (other, PermissionOptionKind::AllowOnce),
            };
            map.insert(s.to_string(), decision.clone());
            options.push(PermissionOption {
                option_id: s.to_string(),
                name: name.to_string(),
                kind,
            });
        } else if let Some(obj) = decision.as_object() {
            if obj.contains_key("acceptWithExecpolicyAmendment") {
                // The rule is the command's argv as Codex runs it (`/bin/zsh -lc …`); the card shows
                // the command itself, so the button only says what it does (Flux translates it).
                let opt_id = format!("execpolicy-{idx}");
                let name = "Always allow this command".to_string();
                map.insert(opt_id.clone(), decision.clone());
                options.push(PermissionOption {
                    option_id: opt_id,
                    name,
                    kind: PermissionOptionKind::AllowAlways,
                });
            } else if let Some(net) = obj.get("applyNetworkPolicyAmendment") {
                let host = net["network_policy_amendment"]["host"]
                    .as_str()
                    .unwrap_or("host");
                let action = net["network_policy_amendment"]["action"]
                    .as_str()
                    .unwrap_or("allow");
                let opt_id = format!("netpolicy-{idx}");
                let kind = if action == "deny" {
                    PermissionOptionKind::RejectAlways
                } else {
                    PermissionOptionKind::AllowAlways
                };
                map.insert(opt_id.clone(), decision.clone());
                options.push(PermissionOption {
                    option_id: opt_id,
                    name: format!("{action} {host}"),
                    kind,
                });
            }
        }
    }

    (options, map, has_cancel)
}

pub(in crate::model::translate) fn describe_requested_permissions(permissions: &Value) -> String {
    let mut parts = Vec::new();
    if let Some(fs) = permissions.get("fileSystem").filter(|v| v.is_object()) {
        for (label, key) in [("Read", "read"), ("Write", "write")] {
            let paths: Vec<&str> = fs[key]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            if !paths.is_empty() {
                parts.push(format!("{label}: {}", paths.join(", ")));
            }
        }
        if let Some(entries) = fs["entries"].as_array() {
            for entry in entries {
                let mode = entry["access"].as_str().unwrap_or("access");
                let path = entry["path"]["path"]
                    .as_str()
                    .or_else(|| entry["path"]["pattern"].as_str())
                    .or_else(|| entry["path"]["value"]["kind"].as_str())
                    .unwrap_or("*");
                parts.push(format!("{mode}: {path}"));
            }
        }
    }
    if permissions["network"]["enabled"].as_bool() == Some(true) {
        parts.push("Network access".to_string());
    }
    parts.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remembered_command_rule_reads_as_one_plain_choice() {
        let decisions = vec![
            json!("accept"),
            json!({"acceptWithExecpolicyAmendment": {
                "execpolicy_amendment": ["/bin/zsh", "-lc", "echo ok > done.txt"]
            }}),
            json!("decline"),
        ];
        let (options, map, _) = build_command_options(Some(&decisions));
        let always: Vec<_> = options
            .iter()
            .filter(|option| option.kind == PermissionOptionKind::AllowAlways)
            .collect();
        assert_eq!(always.len(), 1);
        assert_eq!(always[0].name, "Always allow this command");
        assert!(map.contains_key(&always[0].option_id));
    }
}
