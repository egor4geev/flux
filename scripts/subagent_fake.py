"""Shared MCP conversation for the three fake CLIs. Enabled only in subagent scenarios."""
import json
import os
import time
from itertools import count


def record(**data):
    with open(os.environ["FLUX_FAKE_DELEGATION"], "a", encoding="utf-8") as log:
        log.write(json.dumps(data, ensure_ascii=False) + "\n")


def turn(text, rpc, cwd):
    ids = count(100)
    record(prompt=text, cwd=cwd)

    def request(method, **params):
        return rpc({"jsonrpc": "2.0", "id": next(ids), "method": method, "params": params}) or {}

    def call(name, **args):
        reply = request("tools/call", name=name, arguments=args)
        result = reply.get("result") or {}
        error = result.get("isError", False) or "error" in reply
        payload = (result.get("content") or [{}])[0].get("text", "")
        if not error:
            payload = json.loads(payload)
        record(tool=name, error=error, output=payload)
        return payload

    if "[Reply from subagent " in text:
        return "Received the review."
    if "[Follow-up from parent agent " in text:
        return "Follow-up completed."
    if "private-note" in text:
        return "Private response."
    request("initialize", protocolVersion="2025-11-25", capabilities={},
            clientInfo={"name": "fake", "version": "1"})
    listed = request("tools/list")
    names = [t["name"] for t in listed["result"]["tools"]]
    record(tools=names)
    agent = os.environ["FLUX_FAKE_CHILD"]
    if "[Task from parent agent " in text:
        call("spawn_agent", agent=agent, mode="read_only", title="Forbidden", prompt="Denied")
        time.sleep(1.2)
        return "Reviewed the changes. All checks passed."
    worktree = "isolate" in text
    child = call("spawn_agent", agent=agent, title="Review", prompt="Check the changes.",
                 mode="edit" if worktree or "permissions" in text else "read_only", use_worktree=worktree)
    sid = child["session_id"]
    call("list_subagents")
    call("get_agent_status", session_id="unrelated")
    if "stop-test" in text:
        time.sleep(3)
    else:
        for i in range(10 if "limit-test" in text else 1):
            call("send_agent_message", session_id=sid, message="Check item %d." % (i + 1))
        call("get_agent_status", session_id=sid)
        call("read_agent_messages", session_id=sid, limit=1, offset=0)
    return "Review assigned."
