//! Check the captured protocol contracts offline, without starting a CLI or using an account.

use serde_json::Value;

fn frames(trace: &str) -> Vec<Value> {
    let mut pending = std::collections::HashSet::new();
    let mut frames = Vec::new();
    for line in trace.lines() {
        let row: Value = serde_json::from_str(line).expect("fixture frame");
        let message = &row["message"];
        let client = match row["from"].as_str() {
            Some("client") => true,
            Some("server") => false,
            _ => panic!("unknown frame direction"),
        };
        // Both peers issue requests, and their numeric ID spaces can overlap.
        if let Some(method) = message.get("method") {
            assert!(method.is_string());
            if let Some(id) = message.get("id") {
                assert!(pending.insert((client, id.clone())));
            }
        } else {
            let id = message.get("id").expect("response id");
            assert!(pending.remove(&(!client, id.clone())));
            assert_ne!(
                message.get("result").is_some(),
                message.get("error").is_some()
            );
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

fn completed<'a>(frames: &'a [Value], kind: &str) -> &'a Value {
    frames
        .iter()
        .filter(|m| m["method"] == "item/completed")
        .map(|m| &m["params"]["item"])
        .find(|item| item["type"] == kind)
        .expect("completed item")
}

fn deltas(frames: &[Value], method: &str, item: &Value) -> String {
    frames
        .iter()
        .filter(|m| m["method"] == method && m["params"]["itemId"] == item["id"])
        .map(|m| m["params"]["delta"].as_str().expect("text delta"))
        .collect()
}

#[test]
fn vision_turn_streams_the_answer_and_reports_usage() {
    let f = frames(include_str!("fixtures/vision.jsonl"));
    let input = completed(&f, "userMessage");
    assert!(
        input["content"][1]["url"]
            .as_str()
            .unwrap()
            .starts_with("data:image/png;base64,")
    );
    let answer = completed(&f, "agentMessage");
    assert_eq!(
        deltas(&f, "item/agentMessage/delta", answer),
        answer["text"].as_str().unwrap()
    );
    assert_eq!(answer["text"], "Blue");
    assert!(f.iter().any(|m| {
        m["method"] == "thread/tokenUsage/updated"
            && m["params"]["tokenUsage"]["last"]["totalTokens"]
                .as_u64()
                .unwrap()
                > 0
    }));
}

#[test]
fn file_change_payload_depends_on_the_operation() {
    let f = frames(include_str!("fixtures/changes.jsonl"));
    let changes = completed(&f, "fileChange")["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 4);
    assert_eq!(changes[0]["kind"]["type"], "add");
    assert_eq!(changes[0]["diff"], "added\n");
    assert_eq!(
        changes[1]["diff"],
        "@@ -1,3 +1,3 @@\n alpha\n-мир 🌊\n+world 🌍\n omega\n"
    );
    let destination = changes[2]["kind"]["move_path"].as_str().unwrap();
    let hunk = changes[2]["diff"]
        .as_str()
        .unwrap()
        .strip_suffix(&format!("\n\nMoved to: {destination}"))
        .unwrap();
    assert_eq!(hunk, "@@ -1 +1 @@\n-move me\n+moved\n");
    assert_eq!(changes[3]["kind"]["type"], "delete");
    assert_eq!(changes[3]["diff"], "gone\n");
}

#[test]
fn declined_changes_still_contain_the_proposed_patch() {
    for (trace, decision, status) in [
        (
            include_str!("fixtures/allowed.jsonl"),
            "accept",
            "completed",
        ),
        (include_str!("fixtures/denied.jsonl"), "decline", "declined"),
    ] {
        let f = frames(trace);
        for kind in ["fileChange", "commandExecution"] {
            let method = format!("item/{kind}/requestApproval");
            let request = f.iter().find(|m| m["method"] == method).unwrap();
            let item = completed(&f, kind);
            assert_eq!(request["params"]["itemId"], item["id"]);
            assert_eq!(reply(&f, &method)["result"]["decision"], decision);
            assert_eq!(item["status"], status);
        }
        assert_eq!(completed(&f, "fileChange")["changes"][0]["diff"], "alpha\n");
    }
}

#[test]
fn questions_can_be_inline_or_blocking_requests() {
    let f = frames(include_str!("fixtures/inline-question.jsonl"));
    let message = completed(&f, "agentMessage");
    assert_eq!(message["delivery"], "async");
    assert_eq!(message["questions"][0]["options"][0], "English");
    let f = frames(include_str!("fixtures/interactive.jsonl"));
    let method = "item/tool/requestUserInput";
    let p = &f.iter().find(|m| m["method"] == method).unwrap()["params"];
    assert_eq!(p["isBlocking"], true);
    let q = &p["questions"][0];
    assert_eq!(
        reply(&f, method)["result"]["answers"][q["id"].as_str().unwrap()]["answers"][0],
        q["options"][0]["label"]
    );
    let plan = completed(&f, "plan");
    assert_eq!(
        deltas(&f, "item/plan/delta", plan),
        plan["text"].as_str().unwrap()
    );
}

#[test]
fn mcp_and_dynamic_tools_have_distinct_result_formats() {
    let f = frames(include_str!("fixtures/flux-tool.jsonl"));
    let mcp = completed(&f, "mcpToolCall");
    assert_eq!(mcp["server"], "flux");
    assert_eq!(
        mcp["result"]["content"][0]["text"],
        "add.txt, edit.txt, new.txt"
    );
    let f = frames(include_str!("fixtures/dynamic-tool.jsonl"));
    let result = &reply(&f, "item/tool/call")["result"];
    assert_eq!(result["contentItems"][0]["text"], "dyn-ok");
    assert_eq!(completed(&f, "dynamicToolCall")["success"], true);
}

#[test]
fn generated_image_payload_arrives_on_completion() {
    let f = frames(include_str!("fixtures/generated.jsonl"));
    let start = &f[0]["params"]["item"];
    let end = completed(&f, "imageGeneration");
    assert_eq!(start["id"], end["id"]);
    assert_eq!(start["result"], "");
    assert_eq!(end["status"], "completed");
    assert!(end["result"].as_str().unwrap().starts_with("iVBORw0KGgo"));
    assert!(end["savedPath"].as_str().unwrap().ends_with(".png"));
    assert!(end["revisedPrompt"].is_string());
    assert!(end.get("fileId").is_none());
}

#[test]
fn child_lifecycle_is_correlated_by_agent_thread_id() {
    let f = frames(include_str!("fixtures/subagent.jsonl"));
    let activity: Vec<_> = f
        .iter()
        .filter(|m| m["method"] == "item/completed")
        .map(|m| &m["params"]["item"])
        .filter(|item| item["type"] == "subAgentActivity")
        .collect();
    assert_eq!(activity.len(), 2);
    assert_eq!(activity[0]["kind"], "started");
    assert_eq!(activity[1]["kind"], "completed");
    assert_eq!(activity[0]["agentThreadId"], activity[1]["agentThreadId"]);
    let wait = completed(&f, "collabAgentToolCall");
    assert_eq!(wait["tool"], "wait");
    assert_ne!(wait["senderThreadId"], activity[0]["agentThreadId"]);
    assert_eq!(wait["receiverThreadIds"], serde_json::json!([]));
}
