"""Shared MCP conversation for the three fake CLIs. Enabled only in subagent scenarios."""
import json
import os
import runpy
import time
from itertools import count

# Long enough for Flux to recognize it in the output of a command.
REPORT = "\n".join((
    "## The review is ready",
    "",
    "- **Checked:** the parser, the tables and the links between them, with a test for every case.",
    "- **Not checked:** documents over ten megabytes and the ones with \"mixed\" line endings.",
    "",
    "All checks passed.",
))


def record(**data):
    with open(os.environ["FLUX_FAKE_DELEGATION"], "a", encoding="utf-8") as log:
        log.write(json.dumps(data, ensure_ascii=False) + "\n")


def turn(text, rpc, cwd):
    # The checks of the tools that run and debug have their turns in a script of their own.
    # What a plugin has attached stands before the user's words.
    words = text.rpartition("</attachment>")[2].strip()
    if words.startswith("run-tools-") and os.environ.get("FLUX_FAKE_RUN_TOOLS"):
        return runpy.run_path(os.environ["FLUX_FAKE_RUN_TOOLS"])["turn"](words, rpc, record)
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
    if text in ("mid-test", "early-test", "batch-test", "second-test", "deny-test", "unread-test"):
        return race(text, agent, call)
    if "[Task from parent agent " in text:
        if "Stream this report" in text:
            return '| "путь" | C:\\src | 📝\n|---|---|\nUnread suffix.'

        call("spawn_agent", agent=agent, mode="read_only", title="Forbidden", prompt="Denied")
        # Slowly: long enough for the user to write into the chat meanwhile.
        time.sleep(3 if "slowly" in text else 1.2)
        return REPORT if "Write a report." in text else "Reviewed the changes. All checks passed."
    if any(case in text for case in ("read-test", "command-test", "recall-test")):
        return learn(text, agent, call)
    worktree = "isolate" in text
    task = "Check the changes slowly." if "note-test" in text else "Check the changes."
    child = call("spawn_agent", agent=agent, title="Review", prompt=task,
                 mode="edit" if worktree or "permissions" in text else "read_only", use_worktree=worktree)
    sid = child["session_id"]
    call("list_subagents")
    call("get_agent_status", session_id="unrelated")
    if "stop-test" in text:
        time.sleep(3)
    else:
        for i in range(10 if "long-test" in text else 1):
            call("send_agent_message", session_id=sid, message="Check item %d." % (i + 1))
        call("get_agent_status", session_id=sid)
        call("read_agent_messages", session_id=sid, limit=1, offset=0)
    return "Review assigned."


def learn(case, agent, call):
    """The parent learns how the task went before its own turn ends: no letter should follow."""
    child = call("spawn_agent", agent=agent, title="Review", prompt="Write a report.", mode="read_only")
    sid = child["session_id"]
    call("list_subagents")
    call("get_agent_status", session_id="unrelated")
    if "recall-test" in case:
        time.sleep(0.6)
        call("interrupt_agent", session_id=sid)
    while call("get_agent_status", session_id=sid)["status"] == "working":
        time.sleep(0.2)
    if "command-test" in case:
        return "The report is taken.", REPORT
    if "read-test" in case:
        call("read_agent_messages", session_id=sid)
    return "The report is taken."


def race(case, agent, call):
    def spawn(name, task):
        return call("spawn_agent", agent=agent, title=name, prompt=task, mode="read_only")["session_id"]

    def wait(sid):
        for _ in range(60):
            if call("get_agent_status", session_id=sid)["status"] not in ("working", "idle"):
                return
            time.sleep(0.1)
        raise TimeoutError(sid)

    if case == "deny-test":
        child = spawn("Restricted", "cancel-me read-only denial")
    elif case == "batch-test":
        child = spawn("One", "Check A.")
        other = spawn("Two", "Check B.")
        wait(other)
    else:
        child = spawn("Review", "Stream this report")
        if case in ("mid-test", "early-test"):
            for _ in range(40):
                page = call("read_agent_messages", session_id=child, offset=1)
                if page["messages"]:
                    break
                time.sleep(0.08)
            record(page=page)
            open(os.environ["FLUX_FAKE_DELEGATION"] + ".read", "w").close()
        if case == "second-test":
            wait(child)
            call("send_agent_message", session_id=child, message="Another task.")
    wait(child)
    return "Review assigned."
