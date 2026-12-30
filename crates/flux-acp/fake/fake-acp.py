#!/usr/bin/env python3
"""Fake Antigravity CLI (`agy`) for Flux `flux-acp` integration tests and UI scenarios.

Implements:
  --version
  models
  conversations clean --yes <id>
  -p /usage --output-format json
  --login
  --mcp-bridge <endpoint>  (stdio bridge relay for tests when `current_exe()` is the test binary)
  acp                      (JSON-RPC 2.0 ACP v1 server over stdio)

Environment knobs:
  FAKE_ACP_STATE_DIR     Directory persisting fake sessions across invocations
  FAKE_ACP_UNAUTH=1      Return -32000 "Authentication required" on session/list and session/new
  FAKE_ACP_LOG           Optional path to log launched argv and proxy env
  FAKE_ACP_REPEAT_TITLE=1 Re-emit `session_info_update` on every prompt (tests title refinement & lock)
"""

# `str | None` in annotations stays unevaluated: macOS's own python3 is 3.9.
from __future__ import annotations

import json
import os
import socket
import subprocess
import sys
import threading
import time
import uuid


MODELS = [
    ("gemini-4-neon-high", "Gemini 4 Neon (High)"),
    ("gemini-4-neon-xhigh", "Gemini 4 Neon (XHigh)"),
    ("gemini-4-neon-medium", "Gemini 4 Neon (Medium)"),
    ("gemini-4-neon-low", "Gemini 4 Neon (Low)"),
    ("gemini-4-hydrogen-high", "Gemini 4 Hydrogen (High)"),
    ("gemini-4-hydrogen-medium", "Gemini 4 Hydrogen (Medium)"),
    ("gemini-4-hydrogen-low", "Gemini 4 Hydrogen (Low)"),
    ("gemini-pro-orchestrator-neon", "Orchestrator (Neon)"),
]

MODES = [
    {
        "id": "default",
        "name": "Default",
        "description": "Ask before edits and commands, per your permission settings.",
    },
    {
        "id": "accept-edits",
        "name": "Accept edits",
        "description": "Approve file edits in the workspace without asking.",
    },
    {
        "id": "auto",
        "name": "Auto",
        "description": "Approve edits and safe commands; ask before irreversible actions.",
    },
    {
        "id": "plan",
        "name": "Plan",
        "description": "Plan carefully before executing a task.",
    },
]

COMMANDS = [
    {"name": "plan", "description": "Plan carefully before executing a task."},
    {"name": "compact", "description": "Compact conversation context."},
]


def delegation(text, rpc, cwd):
    import runpy
    from pathlib import Path
    script = Path(__file__).resolve().parents[3] / "scripts" / "subagent_fake.py"
    return runpy.run_path(str(script))["turn"](text, rpc, cwd)


def run_mcp_bridge(endpoint: str) -> None:
    token = os.environ.get("FLUX_MCP_TOKEN", "")
    if endpoint.startswith("fifo://"):
        d = endpoint[len("fifo://"):]
        req_f = open(os.path.join(d, "req.fifo"), "w", encoding="utf-8", buffering=1)
        res_f = open(os.path.join(d, "res.fifo"), "r", encoding="utf-8", buffering=1)
        req_f.write(f"AUTH {token}\n")
        req_f.flush()

        def sock_to_out():
            for line in res_f:
                sys.stdout.write(line)
                sys.stdout.flush()

        t = threading.Thread(target=sock_to_out, daemon=True)
        t.start()
        for line in sys.stdin:
            req_f.write(line)
            req_f.flush()
        req_f.close()
        t.join(timeout=1)
        res_f.close()
        return

    if endpoint.startswith("tcp://"):
        host, port = endpoint[len("tcp://"):].rsplit(":", 1)
        sock = socket.create_connection((host, int(port)))
    else:
        sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        sock.connect(endpoint)

    sock_w = sock.makefile("w", encoding="utf-8", buffering=1)
    sock_r = sock.makefile("r", encoding="utf-8", buffering=1)
    sock_w.write(f"AUTH {token}\n")
    sock_w.flush()

    def sock_to_out():
        for line in sock_r:
            sys.stdout.write(line)
            sys.stdout.flush()

    t = threading.Thread(target=sock_to_out, daemon=True)
    t.start()
    for line in sys.stdin:
        sock_w.write(line)
        sock_w.flush()
    sock_w.close()
    t.join(timeout=1)
    sock.close()


def state_path(sid: str) -> str | None:
    root = os.environ.get("FAKE_ACP_STATE_DIR")
    if not root:
        return None
    os.makedirs(root, exist_ok=True)
    return os.path.join(root, f"{sid}.json")


def save_session(data: dict) -> None:
    p = state_path(data["sessionId"])
    if not p:
        return
    with open(p, "w", encoding="utf-8") as f:
        json.dump(data, f)


def load_saved(sid: str) -> dict | None:
    p = state_path(sid)
    if not p or not os.path.exists(p):
        return None
    with open(p, "r", encoding="utf-8") as f:
        return json.load(f)


def list_saved() -> list[dict]:
    root = os.environ.get("FAKE_ACP_STATE_DIR")
    if not root or not os.path.isdir(root):
        return []
    out = []
    for name in os.listdir(root):
        if name.endswith(".json"):
            try:
                with open(os.path.join(root, name), "r", encoding="utf-8") as f:
                    out.append(json.load(f))
            except Exception:
                pass
    return out


class AcpServer:
    def __init__(self) -> None:
        self.write_lock = threading.Lock()
        self.req_seq = 0
        self.pending_client_replies: dict[str, tuple[threading.Event, dict]] = {}
        self.sessions: dict[str, dict] = {}
        self.mcp_procs: dict[str, subprocess.Popen] = {}
        self.cancel_events: dict[str, threading.Event] = {}
        self.active_prompts: dict[str, list[tuple[int, threading.Event]]] = {}
        # A delegated turn steered on its way: its prompt -> the prompt it ends under, and what that one said.
        self.taken_over: dict[int, tuple[int, str]] = {}

    def send(self, msg: dict) -> None:
        line = json.dumps(msg, ensure_ascii=False) + "\n"
        with self.write_lock:
            sys.stdout.write(line)
            sys.stdout.flush()

    def send_result(self, req_id, result: dict) -> None:
        self.send({"jsonrpc": "2.0", "id": req_id, "result": result})

    def send_error(self, req_id, code: int, message: str) -> None:
        self.send({"jsonrpc": "2.0", "id": req_id, "error": {"code": code, "message": message}})

    def send_update(self, sid: str, update: dict) -> None:
        self.send({
            "jsonrpc": "2.0",
            "method": "session/update",
            "params": {"sessionId": sid, "update": update},
        })

    def ask_client(self, method: str, params: dict, cancel_ev: threading.Event) -> dict | None:
        self.req_seq += 1
        # Real `agy acp` uses string IDs for agent->client requests!
        req_id = str(self.req_seq)
        ev = threading.Event()
        box: dict = {}
        self.pending_client_replies[req_id] = (ev, box)
        self.send({"jsonrpc": "2.0", "id": req_id, "method": method, "params": params})
        while not ev.is_set():
            if cancel_ev.is_set():
                self.pending_client_replies.pop(req_id, None)
                return None
            ev.wait(timeout=0.05)
        self.pending_client_replies.pop(req_id, None)
        return box.get("result")

    def config_options(self, sess: dict) -> list[dict]:
        return [
            {
                "id": "model",
                "name": "Model",
                "category": "model",
                "type": "select",
                "currentValue": sess["model"],
                "options": [
                    {"value": "gemini-4-neon", "name": "Gemini 4 Neon"},
                    {"value": "gemini-4-hydrogen", "name": "Gemini 4 Hydrogen"},
                    {"value": "gemini-pro-orchestrator-neon", "name": "Orchestrator (Neon)"},
                ],
            },
            {
                "id": "thought_level",
                "name": "Thinking Level",
                "category": "thought_level",
                "type": "select",
                "currentValue": sess["effort"],
                "options": [
                    {"value": "low", "name": "Low"},
                    {"value": "medium", "name": "Medium"},
                    {"value": "high", "name": "High"},
                    {"value": "xhigh", "name": "Extra"},
                ],
            },
            {
                "id": "mode",
                "name": "Mode",
                "category": "mode",
                "type": "select",
                "currentValue": sess["mode"],
                "options": [
                    {"value": m["id"], "name": m["name"], "description": m["description"]}
                    for m in MODES
                ],
            },
        ]

    def session_payload(self, sess: dict) -> dict:
        return {
            "sessionId": sess["sessionId"],
            "models": {
                "currentModelId": f"{sess['model']}-{sess['effort']}",
                "availableModels": [{"modelId": mid, "name": name} for mid, name in MODELS],
            },
            "modes": {
                "currentModeId": sess["mode"],
                "availableModes": MODES,
            },
            "configOptions": self.config_options(sess),
            "_meta": {
                "antigravity": {
                    "tier": {
                        "name": "Google AI Pro",
                        "id": "g1-pro-tier",
                        "upgradeUri": "https://antigravity.google/g1-upgrade",
                    }
                }
            },
        }

    def spawn_mcp_servers(self, sid: str, servers: list[dict]) -> None:
        for srv in servers:
            if srv.get("name") == "flux":
                env = os.environ.copy()
                for pair in srv.get("env", []):
                    env[pair["name"]] = pair["value"]
                proc = subprocess.Popen(
                    [srv["command"], *srv.get("args", [])],
                    stdin=subprocess.PIPE,
                    stdout=subprocess.PIPE,
                    stderr=subprocess.PIPE,
                    text=True,
                    env=env,
                    bufsize=1,
                )
                self.mcp_procs[sid] = proc

    def mcp_rpc(self, sid: str, msg: dict) -> dict | None:
        proc = self.mcp_procs.get(sid)
        if not proc or not proc.stdin or not proc.stdout:
            return None
        proc.stdin.write(json.dumps(msg) + "\n")
        proc.stdin.flush()
        if "id" not in msg:
            return None
        line = proc.stdout.readline()
        if not line:
            return None
        return json.loads(line)

    def stuck_turn(self):
        """A command in a session of its own, as the real CLI runs them, and no reaction to Stop."""
        child = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(30)"],
                                 start_new_session=not os.environ.get("FLUX_FAKE_CHILD_IN_GROUP"))
        path = os.environ.get("FLUX_FAKE_CHILD_PID")
        if path:
            with open(path, "w") as file:
                file.write(str(child.pid))
        time.sleep(30)

    def handle_prompt(self, req_id, params: dict) -> None:
        sid = params["sessionId"]
        sess = self.sessions.get(sid)
        if not sess:
            self.send_error(req_id, -32602, f"Unknown session {sid}")
            return

        blocks = params.get("prompt", [])
        text = " ".join(b.get("text", "") for b in blocks if b.get("type") == "text")
        has_image = any(b.get("type") == "image" for b in blocks)

        # Mid-turn steering: if an earlier prompt is still active on this session, resolve it
        # immediately without `usage` (matching real `agy acp`, PROTOCOL.md §4.3) and take over.
        in_flight = self.active_prompts.setdefault(sid, [])
        if in_flight:
            prev_id, prev_steer = in_flight.pop(0)
            self.send_result(prev_id, {"stopReason": "end_turn"})
            if os.environ.get("FLUX_FAKE_DELEGATION"):
                # The turn goes on, then answers the new prompt and ends under it (PROTOCOL.md §4.3).
                self.taken_over[prev_id] = (req_id, text)
                in_flight.append((req_id, prev_steer))
                return
            prev_steer.set()
            time.sleep(0.05)
            self.send_update(sid, {
                "sessionUpdate": "agent_message_chunk",
                "content": {"type": "text", "text": f"\n\nSTEERED: {text}"},
            })
            self.send_result(req_id, {
                "stopReason": "end_turn",
                "usage": {"inputTokens": 200, "outputTokens": 20, "totalTokens": 220},
            })
            return

        cancel_ev = threading.Event()
        self.cancel_events[sid] = cancel_ev
        steer_ev = threading.Event()
        in_flight.append((req_id, steer_ev))

        try:
            sess["history"].append({"kind": "user", "text": text})
            if not sess.get("title") or os.environ.get("FAKE_ACP_REPEAT_TITLE") == "1":
                sess["title"] = text[:40] or "Fake Session"
                self.send_update(sid, {"sessionUpdate": "session_info_update", "title": sess["title"]})

            if "ignore-stop" in text:
                save_session(sess)
                self.send_update(sid, {"sessionUpdate": "tool_call", "toolCallId": "stuck",
                                       "title": "sleep 30", "kind": "execute", "status": "in_progress"})
                self.stuck_turn()
                return
            if sess["effort"] != "low":
                self.send_update(sid, {
                    "sessionUpdate": "agent_thought_chunk",
                    "content": {"type": "text", "text": "Thinking through the request."},
                })

            if "stall-stream" in text:
                head = "Checking the build, found **impor"
                tail = "tant** details in the output."
                self.send_update(sid, {
                    "sessionUpdate": "agent_message_chunk",
                    "content": {"type": "text", "text": head},
                })
                if cancel_ev.wait(timeout=3.2):
                    self.send_result(req_id, {"stopReason": "cancelled"})
                    return
                self.send_update(sid, {
                    "sessionUpdate": "agent_message_chunk",
                    "content": {"type": "text", "text": tail},
                })
                reply_text = head + tail
                sess["history"].append({"kind": "assistant", "text": reply_text})
                sess["updatedAt"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
                save_session(sess)
                self.send_result(req_id, {
                    "stopReason": "end_turn",
                    "usage": {"inputTokens": 100, "outputTokens": 20, "totalTokens": 120},
                })
                return

            if "steer-start" in text:
                for i in range(1, 30):
                    if steer_ev.is_set():
                        return
                    if cancel_ev.is_set():
                        self.send_result(req_id, {"stopReason": "cancelled"})
                        return
                    self.send_update(sid, {
                        "sessionUpdate": "agent_message_chunk",
                        "content": {"type": "text", "text": f"part-{i} "},
                    })
                    time.sleep(0.05)
                self.send_result(req_id, {"stopReason": "end_turn", "usage": {"totalTokens": 100}})
                return

            if "cancel-me" in text:
                call_id = f"call_{uuid.uuid4().hex[:8]}"
                self.send_update(sid, {
                    "sessionUpdate": "tool_call",
                    "toolCallId": call_id,
                    "name": "run_command",
                    "kind": "execute",
                    "status": "in_progress",
                    "title": "echo wait-for-cancel",
                    "rawInput": {"CommandLine": "echo wait-for-cancel"},
                })
                reply = self.ask_client("session/request_permission", {
                    "sessionId": sid,
                    "toolCall": {
                        "toolCallId": call_id,
                        "name": "run_command",
                        "kind": "execute",
                        "status": "pending",
                        "title": "echo wait-for-cancel",
                        "rawInput": {"CommandLine": "echo wait-for-cancel"},
                    },
                    "options": [
                        {"optionId": "allow", "name": "Allow", "kind": "allow_once"},
                        {"optionId": "deny", "name": "Deny", "kind": "reject_once"},
                    ],
                }, cancel_ev)
                denied = (reply or {}).get("outcome", {}).get("optionId") == "deny"
                if denied or reply is None or cancel_ev.is_set():
                    self.send_update(sid, {
                        "sessionUpdate": "tool_call_update",
                        "toolCallId": call_id,
                        "name": "run_command",
                        "kind": "execute",
                        "status": "failed",
                        "rawOutput": {"output": ""},
                    })
                    self.send_result(req_id, {"stopReason": "cancelled"})
                    return

            if os.environ.get("FLUX_FAKE_DELEGATION"):
                reply_text = delegation(text, lambda frame: self.mcp_rpc(sid, frame), sess["cwd"])
                if cancel_ev.is_set():
                    self.send_result(req_id, {"stopReason": "cancelled"})
                    return
            elif "edit-file" in text:
                target = os.path.join(sess["cwd"], "hello.txt")
                old_full = ""
                if os.path.exists(target):
                    with open(target, "r", encoding="utf-8", newline="") as f:
                        old_full = f.read()
                new_full = old_full.replace("line 2", "line TWO") if "line 2" in old_full else old_full + "edited\n"
                call_id = f"call_{uuid.uuid4().hex[:8]}"
                raw_in = {"Path": target, "Target": "line 2", "Replacement": "line TWO"}
                self.send_update(sid, {
                    "sessionUpdate": "tool_call",
                    "toolCallId": call_id,
                    "name": "edit_file",
                    "kind": "edit",
                    "status": "in_progress",
                    "title": f"File ../../../{target}",
                    "locations": [{"path": target}],
                    "rawInput": raw_in,
                })
                reply = self.ask_client("session/request_permission", {
                    "sessionId": sid,
                    "toolCall": {
                        "toolCallId": call_id,
                        "name": "edit_file",
                        "kind": "edit",
                        "status": "pending",
                        "title": "File hello.txt",
                        "locations": [{"path": target}],
                        "rawInput": raw_in,
                        "content": [{"type": "diff", "path": target, "oldText": "line 2", "newText": "line TWO"}],
                    },
                    "options": [
                        {"optionId": "allow", "name": "Allow", "kind": "allow_once"},
                        {"optionId": "deny", "name": "Deny", "kind": "reject_once"},
                    ],
                }, cancel_ev)
                opt = (reply or {}).get("outcome", {}).get("optionId")
                if opt == "allow":
                    with open(target, "w", encoding="utf-8", newline="") as f:
                        f.write(new_full)
                    diff_block = {"type": "diff", "path": target, "oldText": old_full, "newText": new_full}
                    self.send_update(sid, {
                        "sessionUpdate": "tool_call_update",
                        "toolCallId": call_id,
                        "name": "edit_file",
                        "kind": "edit",
                        "status": "completed",
                        "locations": [{"path": target}],
                        "rawInput": raw_in,
                        "rawOutput": {},
                        "content": [diff_block],
                    })
                    sess["history"].append({
                        "kind": "tool",
                        "toolCallId": call_id,
                        "name": "edit_file",
                        "toolKind": "edit",
                        "status": "completed",
                        "locations": [{"path": target}],
                        "rawInput": raw_in,
                        "content": [diff_block],
                    })
                    reply_text = "Edited hello.txt."
                else:
                    self.send_update(sid, {
                        "sessionUpdate": "tool_call_update",
                        "toolCallId": call_id,
                        "name": "edit_file",
                        "kind": "edit",
                        "status": "failed",
                        "rawOutput": "user denied permission",
                    })
                    reply_text = "Edit denied."
            elif "write-artifact" in text:
                art_path = f"/Users/fake/.gemini/antigravity-cli/brain/{sid}/implementation_plan.md"
                call_id = f"call_{uuid.uuid4().hex[:8]}"
                raw_in = {
                    "Path": art_path,
                    "Content": "# Plan\n1. Do stuff\n",
                    "ArtifactMetadata": {"Summary": "Plan", "UserFacing": True, "RequestFeedback": True},
                }
                self.send_update(sid, {
                    "sessionUpdate": "tool_call",
                    "toolCallId": call_id,
                    "name": "write_file",
                    "kind": "edit",
                    "status": "in_progress",
                    "locations": [{"path": art_path}],
                    "rawInput": raw_in,
                })
                self.send_update(sid, {
                    "sessionUpdate": "tool_call_update",
                    "toolCallId": call_id,
                    "name": "write_file",
                    "kind": "edit",
                    "status": "completed",
                    "locations": [{"path": art_path}],
                    "rawInput": raw_in,
                    "content": [{"type": "diff", "path": art_path, "newText": "# Plan\n1. Do stuff\n"}],
                })
                reply_text = "Plan written."
            elif "ask-multi" in text:
                call_id = f"call_{uuid.uuid4().hex[:8]}"
                reply = self.ask_client("elicitation/create", {
                    "sessionId": sid,
                    "toolCallId": call_id,
                    "mode": "form",
                    "message": "The agent has a question.",
                    "requestedSchema": {
                        "type": "object",
                        "properties": {
                            "q1": {
                                "type": "array",
                                "title": "Pick toppings",
                                "items": {
                                    "anyOf": [
                                        {"const": "1", "title": "Cheese"},
                                        {"const": "2", "title": "Olives"},
                                    ]
                                },
                            },
                            "q1_other": {"type": "string", "title": "Other"},
                        },
                    },
                }, cancel_ev)
                reply_text = f"ANSWER:{json.dumps(reply)}"
            elif "ask-single" in text:
                call_id = f"call_{uuid.uuid4().hex[:8]}"
                reply = self.ask_client("elicitation/create", {
                    "sessionId": sid,
                    "toolCallId": call_id,
                    "mode": "form",
                    "message": "The agent has a question.",
                    "requestedSchema": {
                        "type": "object",
                        "properties": {
                            "q1": {
                                "type": "string",
                                "title": "Which color?",
                                "oneOf": [
                                    {"const": "1", "title": "Red"},
                                    {"const": "2", "title": "Blue"},
                                ],
                            },
                            "q1_other": {"type": "string", "title": "Other"},
                        },
                    },
                }, cancel_ev)
                reply_text = f"ANSWER:{json.dumps(reply)}"
            elif "run-steps" in text:
                call_id = f"call_{uuid.uuid4().hex[:8]}"
                steps = [
                    {"title": "Inspect", "status": "done"},
                    {"title": "Implement", "status": "in_progress"},
                    {"title": "Verify", "status": "pending"},
                ]
                self.send_update(sid, {
                    "sessionUpdate": "tool_call",
                    "toolCallId": call_id,
                    "name": "update_steps",
                    "kind": "other",
                    "status": "completed",
                    "rawInput": {"steps": steps},
                })
                reply_text = "Steps updated."
            elif "call-mcp" in text:
                # Exercise real MCP bridge: discover -> initialize -> tools/list -> tools/call
                self.mcp_rpc(sid, {"jsonrpc": "2.0", "id": 1, "method": "server/discover"})
                self.mcp_rpc(sid, {"jsonrpc": "2.0", "id": 2, "method": "initialize", "params": {"protocolVersion": "2025-11-25"}})
                self.mcp_rpc(sid, {"jsonrpc": "2.0", "method": "notifications/initialized"})
                listed = self.mcp_rpc(sid, {"jsonrpc": "2.0", "id": 3, "method": "tools/list"}) or {}
                names = [t["name"] for t in listed.get("result", {}).get("tools", [])]

                # 1) Read-only Flux tool: ask permission (Flux auto-approves!) then call MCP bridge.
                ro_id = f"call_{uuid.uuid4().hex[:8]}"
                self.send_update(sid, {
                    "sessionUpdate": "tool_call",
                    "toolCallId": ro_id,
                    "name": "mcp_flux_get_diagnostics",
                    "kind": "other",
                    "status": "pending",
                    "rawInput": {},
                })
                ro_perm = self.ask_client("session/request_permission", {
                    "sessionId": sid,
                    "toolCall": {
                        "toolCallId": ro_id,
                        "name": "mcp_flux_get_diagnostics",
                        "kind": "other",
                        "status": "pending",
                        "rawInput": {},
                    },
                    "options": [
                        {"optionId": "allow", "name": "Allow", "kind": "allow_once"},
                        {"optionId": "deny", "name": "Deny", "kind": "reject_once"},
                    ],
                }, cancel_ev)
                ro_out = ""
                if (ro_perm or {}).get("outcome", {}).get("optionId") == "allow":
                    resp = self.mcp_rpc(sid, {
                        "jsonrpc": "2.0",
                        "id": 4,
                        "method": "tools/call",
                        "params": {"name": "get_diagnostics", "arguments": {"path": "lib.rs"}},
                    }) or {}
                    ro_out = resp.get("result", {}).get("content", [{}])[0].get("text", "")
                    self.send_update(sid, {
                        "sessionUpdate": "tool_call_update",
                        "toolCallId": ro_id,
                        "name": "mcp_flux_get_diagnostics",
                        "kind": "other",
                        "status": "completed",
                        "content": [{"type": "content", "content": {"type": "text", "text": ro_out}}],
                    })

                # 2) Write Flux tool: ask permission (user card!) then call MCP bridge.
                wr_id = f"call_{uuid.uuid4().hex[:8]}"
                self.send_update(sid, {
                    "sessionUpdate": "tool_call",
                    "toolCallId": wr_id,
                    "name": "mcp_flux_write_note",
                    "kind": "other",
                    "status": "pending",
                    "rawInput": {"text": "hi"},
                })
                wr_perm = self.ask_client("session/request_permission", {
                    "sessionId": sid,
                    "toolCall": {
                        "toolCallId": wr_id,
                        "name": "mcp_flux_write_note",
                        "kind": "other",
                        "status": "pending",
                        "rawInput": {"text": "hi"},
                    },
                    "options": [
                        {"optionId": "allow", "name": "Allow", "kind": "allow_once"},
                        {"optionId": "deny", "name": "Deny", "kind": "reject_once"},
                    ],
                }, cancel_ev)
                wr_out = "denied"
                if (wr_perm or {}).get("outcome", {}).get("optionId") == "allow":
                    resp = self.mcp_rpc(sid, {
                        "jsonrpc": "2.0",
                        "id": 5,
                        "method": "tools/call",
                        "params": {"name": "write_note", "arguments": {"text": "hi"}},
                    }) or {}
                    wr_out = resp.get("result", {}).get("content", [{}])[0].get("text", "")
                    self.send_update(sid, {
                        "sessionUpdate": "tool_call_update",
                        "toolCallId": wr_id,
                        "name": "mcp_flux_write_note",
                        "kind": "other",
                        "status": "completed",
                        "content": [{"type": "content", "content": {"type": "text", "text": wr_out}}],
                    })
                reply_text = f"MCP:{','.join(names)}|RO:{ro_out}|WR:{wr_out}"
            elif "echo-proxy" in text:
                reply_text = f"PROXY={os.environ.get('HTTPS_PROXY', '')}"
            elif "commit-msg" in text:
                reply_text = f"feat: generated with {sess['model']}-{sess['effort']}"
            else:
                suffix = " [image]" if has_image else ""
                reply_text = f"Echo({sess['model']}/{sess['effort']}/{sess['mode']}): {text}{suffix}"

            if "Stream this report" in text and os.environ.get("FLUX_FAKE_DELEGATION"):
                scenario = os.environ.get("FLUX_FAKE_RACE")
                prefix = reply_text.split("Unread")[0] if scenario == "mid-test" else reply_text
                self.send_update(sid, {"sessionUpdate": "agent_message_chunk",
                                       "content": {"type": "text", "text": prefix}})
                if scenario == "restart":
                    if cancel_ev.wait(timeout=8):
                        return
                if scenario in ("mid-test", "early-test"):
                    for _ in range(80):
                        if os.path.exists(os.environ["FLUX_FAKE_DELEGATION"] + ".read"):
                            break
                        time.sleep(0.05)
                remaining = reply_text[len(prefix):]
            else:
                remaining = reply_text
            if remaining:
                self.send_update(sid, {
                    "sessionUpdate": "agent_message_chunk",
                    "content": {"type": "text", "text": remaining},
                })
            self.send_update(sid, {
                "sessionUpdate": "usage_update",
                "used": 1234,
                "size": 1048576,
            })
            sess["history"].append({"kind": "assistant", "text": reply_text})
            sess["updatedAt"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
            save_session(sess)
            while req_id in self.taken_over:
                req_id, steered = self.taken_over.pop(req_id)
                self.send_update(sid, {
                    "sessionUpdate": "agent_message_chunk",
                    "content": {"type": "text", "text": f"\n\nSTEERED: {steered}"},
                })
            self.send_result(req_id, {
                "stopReason": "end_turn",
                "usage": {"inputTokens": 100, "outputTokens": 20, "totalTokens": 120},
            })
        finally:
            if (req_id, steer_ev) in in_flight:
                in_flight.remove((req_id, steer_ev))

    def run(self) -> None:
        for raw_line in sys.stdin:
            raw_line = raw_line.strip()
            if not raw_line:
                continue
            try:
                msg = json.loads(raw_line)
            except Exception:
                continue

            # Reply to an agent->client request (string id).
            if "method" not in msg and "id" in msg:
                key = str(msg["id"])
                entry = self.pending_client_replies.get(key)
                if entry:
                    ev, box = entry
                    box["result"] = msg.get("result")
                    ev.set()
                continue

            method = msg.get("method", "")
            req_id = msg.get("id")
            params = msg.get("params") or {}

            if method == "initialize":
                time.sleep(float(os.environ.get("FLUX_FAKE_INIT_DELAY", "0")))
                self.send_result(req_id, {
                    "protocolVersion": 1,
                    "agentInfo": {"name": "Antigravity ACP Server", "version": "1.5.20"},
                    "agentCapabilities": {
                        "loadSession": True,
                        "promptCapabilities": {"image": True, "audio": False, "embeddedContext": True},
                        "sessionCapabilities": {
                            "resume": {},
                            "close": {},
                            "load": {},
                            "list": {},
                            "additionalDirectories": {},
                        },
                    },
                    "authMethods": [
                        {"id": "oauth-personal", "name": "Log in with Google", "description": "Google account"}
                    ],
                })
            elif method == "session/list":
                if os.environ.get("FAKE_ACP_UNAUTH") == "1":
                    self.send_error(req_id, -32000, "Authentication required")
                else:
                    # Intentionally return ALL saved sessions regardless of params.cwd (like real `agy`).
                    items = [
                        {
                            "sessionId": s["sessionId"],
                            "cwd": s["cwd"],
                            "title": s.get("title", ""),
                            "updatedAt": s.get("updatedAt", "2026-11-30T12:00:00Z"),
                        }
                        for s in list_saved()
                    ]
                    self.send_result(req_id, {"sessions": items})
            elif method == "session/new":
                if os.environ.get("FAKE_ACP_UNAUTH") == "1":
                    self.send_error(req_id, -32000, "Authentication required")
                    continue
                sid = os.environ.get("FLUX_FAKE_REPLAY_ID") or str(uuid.uuid4())
                sess = {
                    "sessionId": sid,
                    "cwd": params.get("cwd", os.getcwd()),
                    "model": "gemini-4-neon",
                    "effort": "high",
                    "mode": "default",
                    "title": "",
                    "updatedAt": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                    "history": [],
                }
                self.sessions[sid] = sess
                save_session(sess)
                self.spawn_mcp_servers(sid, params.get("mcpServers") or [])
                self.send_result(req_id, self.session_payload(sess))
                self.send_update(sid, {"sessionUpdate": "available_commands_update", "availableCommands": COMMANDS})
                self.send_update(sid, {"sessionUpdate": "usage_update", "used": 0, "size": 1048576})
            elif method == "session/load":
                sid = params["sessionId"]
                sess = load_saved(sid)
                if not sess:
                    self.send_error(req_id, -32602, f"Session not found: {sid}")
                    continue
                self.sessions[sid] = sess
                self.spawn_mcp_servers(sid, params.get("mcpServers") or [])
                for item in sess.get("history", []):
                    if item["kind"] == "user":
                        self.send_update(sid, {
                            "sessionUpdate": "user_message_chunk",
                            "content": {"type": "text", "text": item["text"]},
                        })
                    elif item["kind"] == "assistant":
                        self.send_update(sid, {
                            "sessionUpdate": "agent_message_chunk",
                            "content": {"type": "text", "text": item["text"]},
                        })
                    elif item["kind"] == "tool":
                        self.send_update(sid, {
                            "sessionUpdate": "tool_call",
                            "toolCallId": item["toolCallId"],
                            "name": item["name"],
                            "kind": item["toolKind"],
                            "status": item["status"],
                            "locations": item.get("locations", []),
                            "rawInput": item.get("rawInput", {}),
                            "content": item.get("content", []),
                        })
                self.send_result(req_id, self.session_payload(sess))
                if sess.get("title"):
                    self.send_update(sid, {"sessionUpdate": "session_info_update", "title": sess["title"]})
            elif method == "session/resume":
                sid = params["sessionId"]
                sess = load_saved(sid) or self.sessions.get(sid)
                if not sess:
                    self.send_error(req_id, -32602, f"Session not found: {sid}")
                    continue
                self.sessions[sid] = sess
                self.spawn_mcp_servers(sid, params.get("mcpServers") or [])
                self.send_result(req_id, self.session_payload(sess))
            elif method == "session/set_config_option":
                sid = params["sessionId"]
                sess = self.sessions.get(sid)
                if not sess:
                    self.send_error(req_id, -32602, f"Unknown session {sid}")
                    continue
                cid = params.get("configId")
                val = params.get("value", "")
                if cid == "model":
                    for suffix in ("-low", "-medium", "-high", "-xhigh"):
                        if val.endswith(suffix):
                            sess["model"] = val[: -len(suffix)]
                            sess["effort"] = suffix[1:]
                            break
                    else:
                        sess["model"] = val
                elif cid == "thought_level":
                    sess["effort"] = val
                elif cid == "mode":
                    sess["mode"] = val
                    self.send_update(sid, {"sessionUpdate": "current_mode_update", "currentModeId": val})
                save_session(sess)
                opts = self.config_options(sess)
                self.send_result(req_id, {"configOptions": opts})
                self.send_update(sid, {"sessionUpdate": "config_option_update", "configOptions": opts})
            elif method == "session/prompt":
                threading.Thread(
                    target=self.handle_prompt, args=(req_id, params), daemon=True
                ).start()
            elif method == "session/cancel":
                sid = params.get("sessionId", "")
                ev = self.cancel_events.get(sid)
                if ev:
                    ev.set()
            elif method == "session/close":
                sid = params.get("sessionId", "")
                proc = self.mcp_procs.pop(sid, None)
                if proc:
                    try:
                        proc.terminate()
                    except Exception:
                        pass
                self.send_result(req_id, {})
            else:
                if req_id is not None:
                    self.send_error(req_id, -32601, f"Method not found: {method}")

        for proc in self.mcp_procs.values():
            try:
                proc.terminate()
            except Exception:
                pass


def main() -> None:
    args = sys.argv[1:]
    log_file = os.environ.get("FAKE_ACP_LOG")
    if log_file:
        with open(log_file, "a", encoding="utf-8") as f:
            f.write(json.dumps({
                "args": args,
                "HTTPS_PROXY": os.environ.get("HTTPS_PROXY"),
                "ALL_PROXY": os.environ.get("ALL_PROXY"),
            }) + "\n")

    if len(args) >= 2 and args[0] == "--mcp-bridge":
        run_mcp_bridge(args[1])
        return

    if args == ["--version"]:
        print("1.5.20")
        return

    if args == ["models"]:
        for mid, name in MODELS:
            print(f"{mid}\t{name}")
        return

    if args == ["--login"]:
        print("Signed in.")
        return

    if len(args) >= 4 and args[:3] == ["conversations", "clean", "--yes"]:
        sid = args[3]
        p = state_path(sid)
        if p and os.path.exists(p):
            os.unlink(p)
        print(f"Cleaned {sid}")
        return

    if "-p" in args and "/usage" in args:
        if os.environ.get("FAKE_ACP_UNAUTH") == "1":
            # Real `agy -p /usage` hangs when unauthenticated; tests must never reach here!
            time.sleep(30)
            return
        payload = {
            "conversation_id": "",
            "status": "SUCCESS",
            "duration_seconds": 0,
            "num_turns": 0,
            "usage": {"input_tokens": 0, "output_tokens": 0, "total_tokens": 0},
            "command": {
                "name": "usage",
                "data": {
                    "groups": [
                        {
                            "name": "Gemini Models",
                            "description": "Gemini 4 Neon, Hydrogen",
                            "buckets": [
                                {
                                    "id": "gemini-5h",
                                    "window": "5h",
                                    "remaining_fraction": 0.72,
                                    "reset_time": "2026-11-30T21:00:00Z",
                                },
                                {
                                    "id": "gemini-weekly",
                                    "window": "weekly",
                                    "remaining_fraction": 0.91,
                                    "reset_time": "2026-12-07T10:00:00Z",
                                },
                            ],
                        },
                        {
                            "name": "Claude and GPT models",
                            "buckets": [
                                {
                                    "id": "3p-5h",
                                    "window": "5h",
                                    "remaining_fraction": 1.0,
                                    "reset_time": "1970-01-01T00:00:00Z",
                                }
                            ],
                        },
                    ]
                },
            },
        }
        print(json.dumps(payload))
        return

    if args and args[0] == "acp":
        AcpServer().run()
        return

    sys.stderr.write(f"fake-acp: unknown args {args}\n")
    sys.exit(2)


if __name__ == "__main__":
    main()
