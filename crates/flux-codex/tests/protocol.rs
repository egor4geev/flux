//! Check the captured protocol contracts offline, without starting a CLI or using an account.

use serde_json::Value;

fn frames(trace: &str) -> Vec<Value> {
    let mut pending = std::collections::HashSet::new();
    let mut frames = Vec::new();
    for line in trace.lines() {
        let row: Value = serde_json::from_str(line).expect("fixture frame");
        let message = &row["message"];
        match row["from"].as_str() {
            Some("client") => {
                assert!(message["method"].is_string());
                if let Some(id) = message["id"].as_u64() {
                    assert!(pending.insert(id));
                }
            }
            Some("server") if message.get("method").is_none() => {
                assert!(pending.remove(&message["id"].as_u64().expect("response id")));
                assert_ne!(
                    message.get("result").is_some(),
                    message.get("error").is_some()
                );
            }
            Some("server") => assert!(message["method"].is_string()),
            _ => panic!("unknown frame direction"),
        }
        frames.push(message.clone());
    }
    assert!(pending.is_empty());
    frames
}

fn reply<'a>(frames: &'a [Value], method: &str) -> &'a Value {
    let request = frames
        .iter()
        .find(|f| f["method"] == method)
        .expect("request");
    frames
        .iter()
        .find(|f| f.get("method").is_none() && f["id"] == request["id"])
        .expect("reply")
}

#[test]
fn offline_catalog_and_authorization_are_independent() {
    let f = frames(include_str!("fixtures/catalog.jsonl"));
    assert!(reply(&f, "account/read")["result"]["account"].is_null());
    assert!(reply(&f, "model/list")["result"]["data"][0]["id"].is_string());
    assert_eq!(
        reply(&f, "account/rateLimits/read")["error"]["code"],
        -32600
    );
}

#[test]
fn paginated_history_retains_command_output_until_reverted() {
    let f = frames(include_str!("fixtures/history.jsonl"));
    assert_eq!(
        reply(&f, "thread/start")["result"]["thread"]["historyMode"],
        "paginated"
    );
    let turn = &reply(&f, "thread/turns/list")["result"]["data"][0];
    let row = &reply(&f, "thread/items/list")["result"]["data"][0];
    assert_eq!(row["turnId"], turn["id"]);
    assert_eq!(row["item"]["aggregatedOutput"], "flux-probe");
    assert_eq!(
        reply(&f, "thread/revert")["result"]["thread"]["turns"],
        serde_json::json!([])
    );
    let f = frames(include_str!("fixtures/list.jsonl"));
    assert_eq!(
        reply(&f, "thread/list")["result"]["data"][0]["id"],
        reply(&f, "thread/resume")["result"]["thread"]["id"]
    );
}

#[test]
fn steering_and_interrupt_share_the_active_turn() {
    let f = frames(include_str!("fixtures/turn.jsonl"));
    assert_eq!(reply(&f, "thread/start")["error"]["code"], -32600);
    let thread = &reply(&f, "thread/read")["result"]["thread"];
    assert_eq!(thread["ephemeral"], true);
    assert_eq!(thread.get("path"), Some(&Value::Null));
    let id = &reply(&f, "turn/start")["result"]["turn"]["id"];
    assert_eq!(&reply(&f, "turn/steer")["result"]["turnId"], id);
    let end = f
        .iter()
        .find(|m| m["method"] == "turn/completed")
        .expect("terminal event");
    assert_eq!(&end["params"]["turn"]["id"], id);
    assert_eq!(end["params"]["turn"]["status"], "interrupted");
}

#[test]
fn experimental_plan_was_accepted_but_the_stream_was_retrying() {
    let f = frames(include_str!("fixtures/plan.jsonl"));
    assert_eq!(
        reply(&f, "turn/start")["result"]["turn"]["status"],
        "inProgress"
    );
    assert!(
        f.iter()
            .any(|m| m["method"] == "error" && m["params"]["willRetry"] == true)
    );
}

#[test]
fn mcp_bridge_returns_tool_content() {
    let f = frames(include_str!("fixtures/mcp.jsonl"));
    let result = &reply(&f, "mcpServer/tool/call")["result"];
    assert_eq!(result["isError"], false);
    assert_eq!(result["content"][0]["text"], "flux-ok");
}
