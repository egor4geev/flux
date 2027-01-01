#!/usr/bin/env python3
"""Fake OpenAI Codex CLI (`codex`) for Flux `flux-codex` integration tests.

Implements:
  --version
  --mcp-bridge <endpoint>  (stdio bridge relay for tests when `current_exe()` is the test binary)
  app-server --stdio       (line-delimited JSON-RPC Codex app-server v2)

Environment knobs:
  FAKE_CODEX_STATE_DIR     Directory persisting fake threads and auth state across invocations
  FAKE_CODEX_UNAUTH=1      Return `account: null` on `account/read` and -32600 on `account/rateLimits/read`
  FAKE_CODEX_NO_QUOTA=1    Return -32600 on `account/rateLimits/read` even when signed in (API-key simulation)
  FAKE_CODEX_LOG           Optional path to append JSON records of launched argv and proxy env
  FLUX_FAKE_INIT_DELAY     Seconds before `initialize` is answered
  FAKE_CODEX_DELAY_START=1 `turn/start` is answered once the file `starting` in the state dir is removed
  FAKE_CODEX_INTERRUPT_FAILURE  `error` or `timeout`: how the first `turn/interrupt` goes wrong
  FLUX_FAKE_CHILD_PID      Path for the pid of the command an `ignore-stop` turn runs

A prompt with `ignore-stop`: the turn agrees to `turn/interrupt` and runs on for half a minute.
"""

from __future__ import annotations

import base64
import json
import os
import socket
import subprocess
import sys
import threading
import time
import uuid

BLUE_PNG_B64 = (
    "iVBORw0KGgoAAAANSUhEUgAAACAAAAAgCAIAAAD8GO2jAAAAKUlEQVR4nO3NQQkAAAgEsItiVJtrCh/"
    "CYP+lek5FIBAIBAKBQCAQfAkWnbJ8W5cinnUAAAAASUVORK5CYII="
)

MODELS_PAGE_1 = [
    {
        "id": "gpt-6.3-astra",
        "model": "gpt-6.3-astra",
        "displayName": "GPT-6.3-Astra",
        "description": "Our most capable and intuitive model.",
        "hidden": False,
        "isDefault": True,
        "supportedReasoningEfforts": [
            {"reasoningEffort": "low", "description": "Fast"},
            {"reasoningEffort": "medium", "description": "Balanced"},
            {"reasoningEffort": "high", "description": "Deep"},
            {"reasoningEffort": "xhigh", "description": "Extra"},
            {"reasoningEffort": "max", "description": "Maximum"},
            {"reasoningEffort": "ultra", "description": "Maximum reasoning with automatic task delegation"},
            {"reasoningEffort": "persistent", "description": "Keep working on long-running tasks"},
        ],
        "defaultReasoningEffort": "low",
        "inputModalities": ["text", "image"],
    }
]

MODELS_PAGE_2 = [
    {
        "id": "gpt-6.3-mini",
        "model": "gpt-6.3-mini",
        "displayName": "GPT-6.3-Mini",
        "description": "Fast lightweight model.",
        "hidden": False,
        "isDefault": False,
        "supportedReasoningEfforts": [
            {"reasoningEffort": "low", "description": "Fast"},
            {"reasoningEffort": "medium", "description": "Balanced"},
        ],
        "defaultReasoningEffort": "low",
        "inputModalities": ["text", "image"],
    },
    {
        "id": "internal-hidden",
        "model": "internal-hidden",
        "displayName": "Hidden",
        "description": "Should be skipped.",
        "hidden": True,
        "isDefault": False,
        "supportedReasoningEfforts": [],
    },
]


def log_launch(argv: list[str]) -> None:
    log_path = os.environ.get("FAKE_CODEX_LOG")
    if not log_path:
        return
    record = {
        "argv": argv,
        "HTTPS_PROXY": os.environ.get("HTTPS_PROXY"),
        "ALL_PROXY": os.environ.get("ALL_PROXY"),
        "HTTP_PROXY": os.environ.get("HTTP_PROXY"),
        "CODEX_SQLITE_HOME": os.environ.get("CODEX_SQLITE_HOME"),
    }
    with open(log_path, "a", encoding="utf-8") as fh:
        fh.write(json.dumps(record) + "\n")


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

        def sock_to_out() -> None:
            for line in res_f:
                sys.stdout.write(line)
                sys.stdout.flush()

        t = threading.Thread(target=sock_to_out, daemon=True)
        t.start()
        for line in sys.stdin:
            req_f.write(line)
            req_f.flush()
        req_f.close()
        t.join(timeout=2)
        return

    if endpoint.startswith("tcp://"):
        host_port = endpoint[len("tcp://"):]
        host, port_s = host_port.rsplit(":", 1)
        sock = socket.create_connection((host, int(port_s)))
    else:
        sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        sock.connect(endpoint)

    sock_file_r = sock.makefile("r", encoding="utf-8")
    sock_file_w = sock.makefile("w", encoding="utf-8", buffering=1)
    sock_file_w.write(f"AUTH {token}\n")
    sock_file_w.flush()

    def sock_to_out() -> None:
        for line in sock_file_r:
            sys.stdout.write(line)
            sys.stdout.flush()

    t = threading.Thread(target=sock_to_out, daemon=True)
    t.start()
    try:
        for line in sys.stdin:
            sock_file_w.write(line)
            sock_file_w.flush()
    finally:
        try:
            sock.shutdown(socket.SHUT_WR)
        except OSError:
            pass
        t.join(timeout=2)
        sock.close()


class FakeAppServer:
    def __init__(self) -> None:
        self.write_lock = threading.Lock()
        self.state_dir = os.environ.get("FAKE_CODEX_STATE_DIR", "")
        self.server_req_id = 0  # Starts at 0 to exercise zero request IDs!
        self.pending_server_reqs: dict[int, tuple[threading.Event, dict]] = {}
        self.threads: dict[str, dict] = {}
        self.active_turn: dict | None = None
        self.active_turn_lock = threading.Lock()
        self._load_state()

    def _state_file(self) -> str | None:
        if not self.state_dir:
            return None
        os.makedirs(self.state_dir, exist_ok=True)
        return os.path.join(self.state_dir, "threads.json")

    def _logout_marker(self) -> str | None:
        if not self.state_dir:
            return None
        os.makedirs(self.state_dir, exist_ok=True)
        return os.path.join(self.state_dir, "signed_out")

    def _is_authenticated(self) -> bool:
        if os.environ.get("FAKE_CODEX_UNAUTH") == "1":
            return False
        marker = self._logout_marker()
        if marker and os.path.exists(marker):
            return False
        return True

    def _load_state(self) -> None:
        sf = self._state_file()
        if sf and os.path.exists(sf):
            try:
                with open(sf, "r", encoding="utf-8") as fh:
                    self.threads = json.load(fh)
            except Exception:
                self.threads = {}

    def _save_state(self) -> None:
        sf = self._state_file()
        if not sf:
            return
        persisted = {tid: t for tid, t in self.threads.items() if not t.get("ephemeral")}
        with open(sf, "w", encoding="utf-8") as fh:
            json.dump(persisted, fh)

    def send(self, obj: dict) -> None:
        line = json.dumps(obj) + "\n"
        with self.write_lock:
            sys.stdout.write(line)
            sys.stdout.flush()

    def notify(self, method: str, params: dict) -> None:
        self.send({"method": method, "params": params, "emittedAtMs": int(time.time() * 1000)})

    def reply(self, req_id, result: dict) -> None:
        self.send({"id": req_id, "result": result})

    def reply_error(self, req_id, code: int, message: str) -> None:
        self.send({"id": req_id, "error": {"code": code, "message": message}})

    def server_request(self, method: str, params: dict, thread_id: str) -> dict:
        rid = self.server_req_id
        self.server_req_id += 1
        ev = threading.Event()
        holder: dict = {}
        self.pending_server_reqs[rid] = (ev, holder)
        self.send({"id": rid, "method": method, "params": params})
        ev.wait(timeout=15)
        self.pending_server_reqs.pop(rid, None)
        self.notify("serverRequest/resolved", {"threadId": thread_id, "requestId": rid})
        return holder.get("result", {})

    def run(self) -> None:
        for raw in sys.stdin:
            line = raw.strip()
            if not line:
                continue
            try:
                msg = json.loads(line)
            except Exception:
                continue
            if "method" not in msg and "id" in msg:
                # Response to a server -> client request.
                rid = msg["id"]
                entry = self.pending_server_reqs.get(rid)
                if entry:
                    ev, holder = entry
                    holder["result"] = msg.get("result", {})
                    ev.set()
                continue
            method = msg.get("method", "")
            req_id = msg.get("id")
            params = msg.get("params") or {}
            if req_id is None:
                continue
            self.handle_request(req_id, method, params)

    def handle_request(self, req_id, method: str, params: dict) -> None:
        if method == "initialize":
            time.sleep(float(os.environ.get("FLUX_FAKE_INIT_DELAY", "0")))
            self.reply(
                req_id,
                {
                    "userAgent": "flux/0.178.0 (FakeOS)",
                    "codexHome": self.state_dir or "/fake/codex",
                    "platformFamily": "unix",
                    "platformOs": "macos",
                },
            )
            return

        if method == "account/read":
            if self._is_authenticated():
                self.reply(
                    req_id,
                    {
                        "account": {
                            "type": "chatgpt",
                            "email": "tester@example.com",
                            "planType": "plus",
                            "workspaceName": None,
                        },
                        "userId": "user-1",
                        "requiresOpenaiAuth": True,
                    },
                )
            else:
                self.reply(
                    req_id,
                    {
                        "account": None,
                        "userId": None,
                        "requiresOpenaiAuth": True,
                    },
                )
            return

        if method == "account/logout":
            marker = self._logout_marker()
            if marker:
                with open(marker, "w", encoding="utf-8") as fh:
                    fh.write("out")
            self.reply(req_id, {})
            return

        if method == "model/list":
            cursor = params.get("cursor")
            if cursor == "page-2":
                self.reply(req_id, {"data": MODELS_PAGE_2, "nextCursor": None})
            else:
                self.reply(req_id, {"data": MODELS_PAGE_1, "nextCursor": "page-2"})
            return

        if method == "account/rateLimits/read":
            if not self._is_authenticated() or os.environ.get("FAKE_CODEX_NO_QUOTA") == "1":
                self.reply_error(req_id, -32600, "codex account authentication required to read rate limits")
                return
            self.reply(
                req_id,
                {
                    "ordinaryUsageAllowed": True,
                    "rateLimits": {
                        "primary": {
                            "usedPercent": 24,
                            "windowDurationMins": 300,
                            "resetsAt": 1797500000,
                        },
                        "secondary": {
                            "usedPercent": 61,
                            "windowDurationMins": 10080,
                            "resetsAt": 1798000000,
                        },
                        "planType": "plus",
                    },
                },
            )
            return

        if method == "skills/list":
            cwds = params.get("cwds") or ["/"]
            self.reply(
                req_id,
                {
                    "data": [
                        {
                            "cwd": cwds[0],
                            "skills": [
                                {
                                    "name": "review-pr",
                                    "description": "Review a pull request",
                                    "path": "/fake/skills/review-pr/SKILL.md",
                                    "scope": "user",
                                    "enabled": True,
                                },
                                {
                                    "name": "disabled-skill",
                                    "description": "Ignored",
                                    "path": "/fake/skills/disabled/SKILL.md",
                                    "scope": "user",
                                    "enabled": False,
                                },
                            ],
                            "errors": [],
                        }
                    ]
                },
            )
            return

        if method == "thread/start":
            # Hidden (ephemeral) sessions only: other tests check the log for MCP tokens.
            log_path = os.environ.get("FAKE_CODEX_LOG")
            if log_path and params.get("ephemeral"):
                with open(log_path, "a", encoding="utf-8") as fh:
                    fh.write(json.dumps({"thread_start": params}) + "\n")
            tid = str(uuid.uuid4())
            now = int(time.time())
            ephemeral = bool(params.get("ephemeral", False))
            cwd = params.get("cwd") or os.getcwd()
            model = params.get("model") or "gpt-6.3-astra"
            config = params.get("config") or {}
            thread = {
                "id": tid,
                "cwd": cwd,
                "ephemeral": ephemeral,
                "historyMode": "paginated",
                "model": model,
                "reasoningEffort": None,
                "createdAt": now,
                "updatedAt": now,
                "recencyAt": now,
                "status": {"type": "idle"},
                "path": None if ephemeral else os.path.join(self.state_dir or "/tmp", f"{tid}.jsonl"),
                "name": None,
                "preview": "",
                "gitInfo": {"branch": "feature/chatgpt"},
                "config": config,
                "approvalPolicy": params.get("approvalPolicy", "on-request"),
                "sandbox": params.get("sandbox", "workspace-write"),
                "turns": [],
            }
            self.threads[tid] = thread
            self._save_state()
            self.reply(
                req_id,
                {
                    "thread": self._wire_thread(thread),
                    "model": model,
                    "cwd": cwd,
                    "approvalPolicy": thread["approvalPolicy"],
                    "approvalsReviewer": "user",
                },
            )
            self.notify("thread/started", {"thread": self._wire_thread(thread)})
            return

        if method == "thread/resume":
            tid = params.get("threadId", "")
            thread = self.threads.get(tid)
            if not thread:
                self.reply_error(req_id, -32600, f"thread not found: {tid}")
                return
            if not params.get("excludeTurns"):
                self.notify(
                    "deprecationNotice",
                    {"summary": "Use excludeTurns: true on thread/resume", "details": None},
                )
            if params.get("config"):
                thread["config"] = params["config"]
            self.reply(
                req_id,
                {
                    "thread": self._wire_thread(thread),
                    "model": thread["model"],
                    "cwd": thread["cwd"],
                    "approvalPolicy": params.get("approvalPolicy", thread["approvalPolicy"]),
                },
            )
            return

        if method == "thread/list":
            items = [self._wire_thread(t) for t in self.threads.values() if not t.get("ephemeral")]
            items.sort(key=lambda t: t["updatedAt"], reverse=True)
            self.reply(req_id, {"data": items, "nextCursor": None})
            return

        if method == "thread/read":
            tid = params.get("threadId", "")
            thread = self.threads.get(tid)
            if not thread:
                self.reply_error(req_id, -32600, f"thread not loaded: {tid}")
                return
            self.reply(req_id, {"thread": self._wire_thread(thread)})
            return

        if method == "thread/turns/list":
            tid = params.get("threadId", "")
            thread = self.threads.get(tid)
            if not thread:
                self.reply_error(req_id, -32600, f"thread not loaded: {tid}")
                return
            turns = list(thread["turns"])
            if params.get("sortDirection") == "desc":
                turns.reverse()
            cursor = params.get("cursor")
            idx = int(cursor) if cursor else 0
            page_size = 1
            slice_turns = turns[idx : idx + page_size]
            next_cursor = str(idx + page_size) if idx + page_size < len(turns) else None
            data = [
                {
                    "id": t["id"],
                    "items": [],
                    "itemsView": "summary",
                    "status": t["status"],
                    "error": None,
                    "durationMs": t.get("durationMs"),
                }
                for t in slice_turns
            ]
            self.reply(req_id, {"data": data, "nextCursor": next_cursor})
            return

        if method == "thread/items/list":
            tid = params.get("threadId", "")
            turn_id = params.get("turnId")
            thread = self.threads.get(tid)
            if not thread:
                self.reply_error(req_id, -32600, f"thread not loaded: {tid}")
                return
            turn = next((t for t in thread["turns"] if t["id"] == turn_id), None)
            rows = []
            if turn:
                for it in turn["items"]:
                    rows.append({"turnId": turn["id"], "item": it})
            self.reply(req_id, {"data": rows, "nextCursor": None})
            return

        if method == "thread/name/set":
            tid = params.get("threadId", "")
            name = params.get("name", "")
            thread = self.threads.get(tid)
            if not thread:
                self.reply_error(req_id, -32600, f"thread not loaded: {tid}")
                return
            thread["name"] = name
            self._save_state()
            self.reply(req_id, {})
            self.notify("thread/name/updated", {"threadId": tid, "threadName": name})
            return

        if method == "thread/delete":
            tid = params.get("threadId", "")
            self.threads.pop(tid, None)
            self._save_state()
            self.reply(req_id, {})
            self.notify("thread/deleted", {"threadId": tid})
            return

        if method == "thread/unsubscribe":
            self.reply(req_id, {"status": "unsubscribed"})
            return

        if method == "turn/start":
            tid = params.get("threadId", "")
            thread = self.threads.get(tid)
            if not thread:
                self.reply_error(req_id, -32600, f"thread not loaded: {tid}")
                return
            turn_id = str(uuid.uuid4())
            turn_obj = {
                "id": turn_id,
                "items": [],
                "itemsView": "notLoaded",
                "status": "inProgress",
                "error": None,
            }
            if os.environ.get("FAKE_CODEX_DELAY_START") and self.state_dir:
                marker = os.path.join(self.state_dir, "starting")
                with open(marker, "w"):
                    pass
                for _ in range(500):
                    if not os.path.exists(marker):
                        break
                    time.sleep(0.01)
            self.reply(req_id, {"turn": turn_obj})
            t = threading.Thread(
                target=self._run_turn,
                args=(thread, turn_id, params),
                daemon=True,
            )
            t.start()
            return

        if method == "turn/steer":
            expected = params.get("expectedTurnId")
            with self.active_turn_lock:
                if not self.active_turn or self.active_turn["id"] != expected:
                    self.reply_error(req_id, -32600, "turn is not active")
                    return
                steer_text = "".join(
                    p.get("text", "") for p in (params.get("input") or []) if p.get("type") == "text"
                )
                self.active_turn["steered"].append(steer_text)
                self.active_turn["wake"].set()
            self.reply(req_id, {"turnId": expected})
            return

        if method == "turn/interrupt":
            fail = os.environ.pop("FAKE_CODEX_INTERRUPT_FAILURE", "")
            if fail == "error":
                return self.reply_error(req_id, -32000, "Interrupt failed")
            if fail == "timeout":
                return
            target_turn = params.get("turnId")
            with self.active_turn_lock:
                if self.active_turn and self.active_turn["id"] == target_turn:
                    self.active_turn["interrupted"] = True
                    self.active_turn["wake"].set()
            self.reply(req_id, {})
            return

        self.reply_error(req_id, -32601, f"Unsupported method: {method}")

    def _wire_thread(self, thread: dict) -> dict:
        return {
            "id": thread["id"],
            "cwd": thread["cwd"],
            "ephemeral": thread["ephemeral"],
            "historyMode": "paginated",
            "model": thread["model"],
            "reasoningEffort": thread.get("reasoningEffort"),
            "createdAt": thread["createdAt"],
            "updatedAt": thread["updatedAt"],
            "recencyAt": thread["recencyAt"],
            "status": thread["status"],
            "path": thread["path"],
            "name": thread["name"],
            "preview": thread["preview"],
            "gitInfo": thread.get("gitInfo"),
            "turns": [],
        }

    def _run_turn(self, thread: dict, turn_id: str, params: dict) -> None:
        tid = thread["id"]
        wake = threading.Event()
        turn_state = {
            "id": turn_id,
            "interrupted": False,
            "steered": [],
            "wake": wake,
        }
        with self.active_turn_lock:
            self.active_turn = turn_state

        inputs = params.get("input") or []
        prompt_text = "\n".join(
            p.get("text", "") for p in inputs if p.get("type") == "text"
        )
        if not thread["preview"]:
            thread["preview"] = prompt_text

        recorded_items: list[dict] = []
        now_ms = int(time.time() * 1000)

        self.notify(
            "turn/started",
            {
                "threadId": tid,
                "turn": {"id": turn_id, "items": [], "itemsView": "notLoaded", "status": "inProgress"},
            },
        )

        user_item = {
            "type": "userMessage",
            "id": f"user-{turn_id}",
            "content": inputs,
            "startedAtMs": now_ms,
            "completedAtMs": now_ms,
        }
        recorded_items.append(user_item)
        self.notify("item/started", {"threadId": tid, "turnId": turn_id, "item": user_item})
        self.notify("item/completed", {"threadId": tid, "turnId": turn_id, "item": user_item})

        approval_policy = params.get("approvalPolicy") or thread.get("approvalPolicy", "on-request")
        sandbox_policy = params.get("sandboxPolicy") or {}
        cwd = thread["cwd"]
        # Without permissions Codex asks about no tool.
        sandbox = sandbox_policy.get("type") or thread.get("sandbox")
        asks = approval_policy != "never" or sandbox not in ("dangerFullAccess", "danger-full-access")

        try:
            if os.environ.get("FLUX_FAKE_DELEGATION"):
                self._scenario_mcp(thread, turn_id, recorded_items, asks, prompt_text)
                if turn_state["interrupted"]:
                    self._finish_turn(thread, turn_id, "interrupted", recorded_items)
                    return
            elif "edit-all" in prompt_text:
                self._scenario_edit_all(thread, turn_id, cwd, approval_policy, recorded_items)
            elif "run-chain" in prompt_text:
                self._scenario_run_chain(thread, turn_id, cwd, recorded_items)
            elif "run-cmd" in prompt_text:
                self._scenario_run_cmd(
                    thread, turn_id, cwd, approval_policy, recorded_items,
                    writes="run-cmd-write" in prompt_text,
                )
            elif "ask-perm" in prompt_text:
                self._scenario_permissions(thread, turn_id, cwd, recorded_items)
            elif "ask-question" in prompt_text:
                self._scenario_question_and_plan(thread, turn_id, recorded_items)
            elif "gen-image-fileid" in prompt_text:
                self._scenario_image_fileid(thread, turn_id, recorded_items)
            elif "gen-image" in prompt_text:
                self._scenario_image(thread, turn_id, recorded_items)
            elif "subagent" in prompt_text:
                self._scenario_subagent(thread, turn_id, recorded_items)
            elif "call-mcp" in prompt_text:
                self._scenario_mcp(thread, turn_id, recorded_items, asks)
            elif "ignore-stop" in prompt_text:
                self._scenario_ignore_stop(tid, turn_id, cwd)
            elif "slow-steer" in prompt_text:
                wake.wait(timeout=4.0)
                if turn_state["interrupted"]:
                    self._finish_turn(thread, turn_id, "interrupted", recorded_items)
                    return
                steered = " + ".join(turn_state["steered"])
                self._emit_agent_message(tid, turn_id, f"steered:{steered}", recorded_items)
            elif "check-policy" in prompt_text:
                info = json.dumps(
                    {
                        "approvalPolicy": approval_policy,
                        "sandboxType": sandbox_policy.get("type"),
                        "model": params.get("model"),
                        "effort": params.get("effort"),
                    },
                    sort_keys=True,
                )
                self._emit_agent_message(tid, turn_id, info, recorded_items)
            else:
                has_img = any(p.get("type") == "image" for p in inputs)
                reply_text = "Blue" if has_img else f"Echo: {prompt_text}"
                self._emit_agent_message(tid, turn_id, reply_text, recorded_items)

            self.notify(
                "thread/tokenUsage/updated",
                {
                    "threadId": tid,
                    "turnId": turn_id,
                    "tokenUsage": {
                        "last": {"totalTokens": 1200, "inputTokens": 1100, "outputTokens": 100},
                        "total": {"totalTokens": 1200, "inputTokens": 1100, "outputTokens": 100},
                        "modelContextWindow": 258400,
                    },
                },
            )
            self._finish_turn(thread, turn_id, "completed", recorded_items)
        finally:
            with self.active_turn_lock:
                if self.active_turn and self.active_turn["id"] == turn_id:
                    self.active_turn = None

    def _emit_agent_message(
        self, tid: str, turn_id: str, text: str, recorded_items: list[dict]
    ) -> None:
        item_id = f"msg-{uuid.uuid4()}"
        mid = len(text) // 2
        if mid > 0:
            self.notify(
                "item/agentMessage/delta",
                {"threadId": tid, "turnId": turn_id, "itemId": item_id, "delta": text[:mid]},
            )
        self.notify(
            "item/agentMessage/delta",
            {"threadId": tid, "turnId": turn_id, "itemId": item_id, "delta": text[mid:]},
        )
        item = {
            "type": "agentMessage",
            "id": item_id,
            "text": text,
            "phase": "final_answer",
        }
        recorded_items.append(item)
        self.notify("item/completed", {"threadId": tid, "turnId": turn_id, "item": item})

    def _finish_turn(
        self, thread: dict, turn_id: str, status: str, recorded_items: list[dict]
    ) -> None:
        tid = thread["id"]
        thread["updatedAt"] = int(time.time())
        thread["turns"].append(
            {"id": turn_id, "status": status, "items": recorded_items, "durationMs": 42}
        )
        self._save_state()
        # Repeat the last agentMessage inside `turn.items` just like real Codex (`vision.jsonl`)
        # to verify client deduplication.
        summary_items = [it for it in recorded_items if it.get("type") == "agentMessage"]
        self.notify(
            "turn/completed",
            {
                "threadId": tid,
                "turn": {
                    "id": turn_id,
                    "items": summary_items,
                    "itemsView": "summary",
                    "status": status,
                    "error": None,
                    "durationMs": 42,
                },
            },
        )

    def _scenario_edit_all(
        self, thread: dict, turn_id: str, cwd: str, approval_policy: str, recorded: list[dict]
    ) -> None:
        tid = thread["id"]
        add_p = os.path.join(cwd, "add.txt")
        edit_p = os.path.join(cwd, "edit.txt")
        old_p = os.path.join(cwd, "old.txt")
        new_p = os.path.join(cwd, "new.txt")
        del_p = os.path.join(cwd, "remove.txt")

        changes = [
            {"path": add_p, "kind": {"type": "add"}, "diff": "added\n"},
            {
                "path": edit_p,
                "kind": {"type": "update", "move_path": None},
                "diff": "@@ -1,3 +1,3 @@\n alpha\n-мир 🌊\n+world 🌍\n omega\n",
            },
            {
                "path": old_p,
                "kind": {"type": "update", "move_path": new_p},
                "diff": f"@@ -1 +1 @@\n-move me\n+moved\n\n\nMoved to: {new_p}",
            },
            {"path": del_p, "kind": {"type": "delete"}, "diff": "gone\n"},
        ]
        item_id = f"fc-{uuid.uuid4()}"
        self.notify(
            "item/started",
            {
                "threadId": tid,
                "turnId": turn_id,
                "item": {
                    "type": "fileChange",
                    "id": item_id,
                    "changes": changes,
                    "status": "inProgress",
                },
            },
        )
        decision = "accept"
        if approval_policy != "never":
            res = self.server_request(
                "item/fileChange/requestApproval",
                {
                    "threadId": tid,
                    "turnId": turn_id,
                    "itemId": item_id,
                    "reason": "Apply four file changes",
                    "grantRoot": None,
                },
                tid,
            )
            decision = res.get("decision", "decline")

        if decision in ("accept", "acceptForSession"):
            # newline="": LF as written, like the real CLI (text mode on Windows would write CRLF).
            with open(add_p, "w", encoding="utf-8", newline="") as fh:
                fh.write("added\n")
            with open(edit_p, "w", encoding="utf-8", newline="") as fh:
                fh.write("alpha\nworld 🌍\nomega\n")
            if os.path.exists(old_p):
                os.remove(old_p)
            with open(new_p, "w", encoding="utf-8", newline="") as fh:
                fh.write("moved\n")
            if os.path.exists(del_p):
                os.remove(del_p)
            status = "completed"
        else:
            status = "declined"

        completed = {
            "type": "fileChange",
            "id": item_id,
            "changes": changes,
            "status": status,
        }
        recorded.append(completed)
        self.notify("item/completed", {"threadId": tid, "turnId": turn_id, "item": completed})
        self._emit_agent_message(tid, turn_id, f"edits:{status}", recorded)

    def _scenario_ignore_stop(self, tid: str, turn_id: str, cwd: str) -> None:
        """A command in a session of its own, as the real CLI runs them, and no reaction to Stop."""
        self._save_state()
        item = {"type": "commandExecution", "id": f"cmd-{uuid.uuid4()}", "command": "/bin/zsh -lc 'sleep 30'",
                "cwd": cwd, "status": "inProgress"}
        self.notify("item/started", {"threadId": tid, "turnId": turn_id, "item": item})
        child = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(30)"],
                                 start_new_session=not os.environ.get("FLUX_FAKE_CHILD_IN_GROUP"))
        path = os.environ.get("FLUX_FAKE_CHILD_PID")
        if path:
            with open(path, "w") as file:
                file.write(str(child.pid))
        time.sleep(30)

    def _scenario_run_chain(self, thread: dict, turn_id: str, cwd: str, recorded: list[dict]) -> None:
        """One shell call with three statements (`FAKE_CODEX_CHAIN_DELAY` seconds of running)."""
        tid = thread["id"]
        item_id = f"cmd-{uuid.uuid4()}"
        cmd = "/bin/zsh -lc 'ls\ncat counter.txt\ngit status --short'"
        item = {"type": "commandExecution", "id": item_id, "command": cmd, "cwd": cwd, "status": "inProgress"}
        self.notify("item/started", {"threadId": tid, "turnId": turn_id, "item": item})
        time.sleep(float(os.environ.get("FAKE_CODEX_CHAIN_DELAY", "0")))
        output = "README.md\ncounter.txt\nvalue = 10\n M counter.txt\n"
        completed = dict(item, status="completed", aggregatedOutput=output, exitCode=0)
        recorded.append(completed)
        self.notify("item/completed", {"threadId": tid, "turnId": turn_id, "item": completed})
        self._emit_agent_message(tid, turn_id, "chain:done", recorded)

    def _scenario_run_cmd(
        self,
        thread: dict,
        turn_id: str,
        cwd: str,
        approval_policy: str,
        recorded: list[dict],
        writes: bool = False,
    ) -> None:
        tid = thread["id"]
        item_id = f"cmd-{uuid.uuid4()}"
        cmd = r"""/bin/zsh -lc "printf 'value = 20\n' >> counter.txt" """ if writes else "/bin/zsh -lc 'printf flux-approval'"
        self.notify(
            "item/started",
            {
                "threadId": tid,
                "turnId": turn_id,
                "item": {
                    "type": "commandExecution",
                    "id": item_id,
                    "command": cmd,
                    "cwd": cwd,
                    "status": "inProgress",
                },
            },
        )
        decision = "accept"
        if approval_policy != "never":
            res = self.server_request(
                "item/commandExecution/requestApproval",
                {
                    "kind": "command",
                    "threadId": tid,
                    "turnId": turn_id,
                    "itemId": item_id,
                    "command": cmd,
                    "cwd": cwd,
                    "availableDecisions": [
                        "accept",
                        {"acceptWithExecpolicyAmendment": {"execpolicy_amendment": ["printf", "flux-approval"]}},
                        "cancel",
                    ],
                },
                tid,
            )
            decision = res.get("decision", "decline")

        accepted = decision == "accept" or isinstance(decision, dict)
        if accepted and writes:
            # What `printf … >> counter.txt` does once approved outside the sandbox.
            with open(os.path.join(cwd, "counter.txt"), "a", encoding="utf-8", newline="") as f:
                f.write("value = 20\n")
        if accepted:
            self.notify(
                "item/commandExecution/outputDelta",
                {"threadId": tid, "turnId": turn_id, "itemId": item_id, "delta": "flux-approval"},
            )
            completed = {
                "type": "commandExecution",
                "id": item_id,
                "command": cmd,
                "cwd": cwd,
                "status": "completed",
                "aggregatedOutput": "flux-approval",
                "exitCode": 0,
            }
        else:
            completed = {
                "type": "commandExecution",
                "id": item_id,
                "command": cmd,
                "cwd": cwd,
                "status": "declined",
                "aggregatedOutput": None,
                "exitCode": None,
            }
        recorded.append(completed)
        self.notify("item/completed", {"threadId": tid, "turnId": turn_id, "item": completed})
        self._emit_agent_message(tid, turn_id, f"cmd:{completed['status']}", recorded)

    def _scenario_permissions(
        self, thread: dict, turn_id: str, cwd: str, recorded: list[dict]
    ) -> None:
        tid = thread["id"]
        res = self.server_request(
            "item/permissions/requestApproval",
            {
                "threadId": tid,
                "turnId": turn_id,
                "itemId": "perm-1",
                "cwd": cwd,
                "reason": "Need temporary network access",
                "permissions": {"network": {"enabled": True}},
                "startedAtMs": int(time.time() * 1000),
            },
            tid,
        )
        scope = res.get("scope")
        granted = bool((res.get("permissions") or {}).get("network", {}).get("enabled"))
        self._emit_agent_message(tid, turn_id, f"perm:{granted}:{scope}", recorded)

    def _scenario_question_and_plan(
        self, thread: dict, turn_id: str, recorded: list[dict]
    ) -> None:
        tid = thread["id"]
        res = self.server_request(
            "item/tool/requestUserInput",
            {
                "threadId": tid,
                "turnId": turn_id,
                "itemId": "ask-1",
                "isBlocking": True,
                "questions": [
                    {
                        "id": "language",
                        "header": "Language",
                        "question": "Which language?",
                        "isOther": True,
                        "isSecret": False,
                        "options": [
                            {"label": "English (Recommended)", "description": "Use Hello"},
                            {"label": "Spanish", "description": "Use Hola"},
                        ],
                    }
                ],
            },
            tid,
        )
        chosen = (
            ((res.get("answers") or {}).get("language") or {}).get("answers") or ["none"]
        )[0]
        self.notify(
            "turn/plan/updated",
            {
                "threadId": tid,
                "turnId": turn_id,
                "plan": [
                    {"step": "Pick language", "status": "completed"},
                    {"step": "Write greeting", "status": "inProgress"},
                ],
            },
        )
        plan_id = f"plan-{uuid.uuid4()}"
        plan_text = f"**Plan** — {chosen}\n"
        self.notify(
            "item/started",
            {"threadId": tid, "turnId": turn_id, "item": {"type": "plan", "id": plan_id, "text": ""}},
        )
        self.notify(
            "item/plan/delta",
            {"threadId": tid, "turnId": turn_id, "itemId": plan_id, "delta": plan_text},
        )
        plan_item = {"type": "plan", "id": plan_id, "text": plan_text}
        recorded.append(plan_item)
        self.notify("item/completed", {"threadId": tid, "turnId": turn_id, "item": plan_item})

    def _scenario_image(self, thread: dict, turn_id: str, recorded: list[dict]) -> None:
        tid = thread["id"]
        item_id = f"img-{uuid.uuid4()}"
        self.notify(
            "item/started",
            {
                "threadId": tid,
                "turnId": turn_id,
                "item": {
                    "type": "imageGeneration",
                    "id": item_id,
                    "status": "in_progress",
                    "revisedPrompt": None,
                    "result": "",
                    "savedPath": None,
                },
            },
        )
        completed = {
            "type": "imageGeneration",
            "id": item_id,
            "status": "completed",
            "revisedPrompt": "A tiny blue square.",
            "result": BLUE_PNG_B64,
            "savedPath": "/fake/generated_images/blue.png",
            "generationId": "gen-1",
        }
        recorded.append(completed)
        self.notify("item/completed", {"threadId": tid, "turnId": turn_id, "item": completed})
        self._emit_agent_message(tid, turn_id, "Generated image.", recorded)

    def _scenario_image_fileid(self, thread: dict, turn_id: str, recorded: list[dict]) -> None:
        tid = thread["id"]
        item_id = f"img-{uuid.uuid4()}"
        completed = {
            "type": "imageGeneration",
            "id": item_id,
            "status": "completed",
            "revisedPrompt": "Remote reference only.",
            "fileId": "file_abc123",
            "result": "",
            "savedPath": None,
        }
        recorded.append(completed)
        self.notify("item/completed", {"threadId": tid, "turnId": turn_id, "item": completed})
        self._emit_agent_message(tid, turn_id, "Done.", recorded)

    def _scenario_subagent(self, thread: dict, turn_id: str, recorded: list[dict]) -> None:
        tid = thread["id"]
        child_tid = f"child-{uuid.uuid4()}"
        start_item = {
            "type": "subAgentActivity",
            "id": f"sa-start-{uuid.uuid4()}",
            "kind": "started",
            "agentThreadId": child_tid,
            "agentPath": "/root/helper",
            "model": "gpt-6.3-mini",
        }
        self.notify("item/started", {"threadId": tid, "turnId": turn_id, "item": start_item})
        self.notify("item/completed", {"threadId": tid, "turnId": turn_id, "item": start_item})

        # Child thread emits its own message and turn completion (must NOT end parent turn!).
        child_msg = {
            "type": "agentMessage",
            "id": f"child-msg-{uuid.uuid4()}",
            "text": "CHILD_OK",
        }
        self.notify("item/completed", {"threadId": child_tid, "turnId": "child-turn", "item": child_msg})
        self.notify(
            "turn/completed",
            {"threadId": child_tid, "turn": {"id": "child-turn", "items": [], "status": "completed"}},
        )

        wait_id = f"wait-{uuid.uuid4()}"
        wait_start = {
            "type": "collabAgentToolCall",
            "id": wait_id,
            "tool": "wait",
            "status": "inProgress",
            "senderThreadId": tid,
            "receiverThreadIds": [],
            "agentsStates": {},
        }
        self.notify("item/started", {"threadId": tid, "turnId": turn_id, "item": wait_start})

        end_item = {
            "type": "subAgentActivity",
            "id": f"sa-done-{uuid.uuid4()}",
            "kind": "completed",
            "agentThreadId": child_tid,
            "agentPath": "/root/helper",
        }
        self.notify("item/started", {"threadId": tid, "turnId": turn_id, "item": end_item})
        self.notify("item/completed", {"threadId": tid, "turnId": turn_id, "item": end_item})

        wait_done = dict(wait_start, status="completed")
        recorded.append(wait_done)
        self.notify("item/completed", {"threadId": tid, "turnId": turn_id, "item": wait_done})
        self._emit_agent_message(tid, turn_id, "Parent saw CHILD_OK", recorded)

    def _may_call(self, rpc, marks: dict, thread_id: str, turn_id: str, message: dict) -> bool:
        """The client's word before a tool that isn't marked as read-only, as Codex CLI 0.178 asks for it."""
        if message.get("method") != "tools/call":
            return True
        if not marks:
            listed = rpc({"jsonrpc": "2.0", "id": "marks", "method": "tools/list"})
            marks.update({tool["name"]: tool for tool in listed["result"]["tools"]})
        name, arguments = message["params"]["name"], message["params"].get("arguments") or {}
        tool = marks.get(name)
        if tool is None or tool["annotations"]["readOnlyHint"]:
            return True
        answer = self.server_request(
            "mcpServer/elicitation/request",
            {
                "threadId": thread_id,
                "turnId": turn_id,
                "serverName": "flux",
                "environmentId": None,
                "mode": "form",
                "_meta": {
                    "codex_approval_kind": "mcp_tool_call",
                    "persist": ["session", "always"],
                    "tool_name": name,
                    "tool_annotations": {"readOnlyHint": False},
                    "tool_title": tool["title"],
                    "tool_description": tool["description"],
                    "tool_params": arguments,
                    "tool_params_display": [
                        {"name": key, "value": value, "display_name": key} for key, value in arguments.items()
                    ],
                },
                "message": f'Allow the flux MCP server to run tool "{name}"?',
                "requestedSchema": {"type": "object", "properties": {}},
            },
            thread_id,
        )
        return answer.get("action") == "accept"

    def _scenario_mcp(
        self, thread: dict, turn_id: str, recorded: list[dict], asks: bool, delegation_prompt=None
    ) -> None:
        tid = thread["id"]
        config = thread.get("config") or {}
        # Flux sends a dotted path (`mcp_servers.flux`), as Codex applies config keys.
        flux_srv = config.get("mcp_servers.flux") or (config.get("mcp_servers") or {}).get("flux")
        if not flux_srv:
            self._emit_agent_message(tid, turn_id, "no-mcp-server", recorded)
            return

        item_id = f"mcp-{uuid.uuid4()}"
        env = os.environ.copy()
        for k, v in (flux_srv.get("env") or {}).items():
            env[k] = str(v)

        proc = subprocess.Popen(
            [flux_srv["command"]] + list(flux_srv.get("args") or []),
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            env=env,
            text=True,
        )
        assert proc.stdin and proc.stdout

        def send(obj: dict) -> None:
            proc.stdin.write(json.dumps(obj) + "\n")
            proc.stdin.flush()

        def rpc(obj: dict) -> dict:
            send(obj)
            return json.loads(proc.stdout.readline())

        marks: dict = {}

        def may_call(message: dict) -> bool:
            return not asks or self._may_call(rpc, marks, tid, turn_id, message)

        def call(message: dict) -> dict:
            if may_call(message):
                return rpc(message)
            refusal = {"type": "text", "text": "user rejected MCP tool call"}
            return {"result": {"content": [refusal], "isError": True}}

        # For what has no answer: a call to cancel and its cancellation.
        call.send = lambda message: may_call(message) and send(message)

        if delegation_prompt is not None:
            try:
                if delegation_prompt == "run-tools-taint":
                    # The chat has read a page before its first call.
                    item = {"type": "webSearch", "id": item_id, "query": "demo", "results": [{}]}
                    for phase in ("started", "completed"):
                        self.notify(f"item/{phase}", {"threadId": tid, "turnId": turn_id, "item": item})
                    time.sleep(0.25)
                reply = delegation(delegation_prompt, call, thread["cwd"])
                # Told before the bridge ends, as ChatGPT does: the bridge is Flux itself, and while
                # another Flux starts, macOS takes seconds to load it for a turn that asks nothing.
                self._emit_agent_message(tid, turn_id, reply, recorded)
            finally:
                proc.stdin.close()
                proc.wait(timeout=5)
            return

        self.notify(
            "item/started",
            {
                "threadId": tid,
                "turnId": turn_id,
                "item": {
                    "type": "mcpToolCall",
                    "id": item_id,
                    "server": "flux",
                    "tool": "echo_tool",
                    "arguments": {"msg": "hello-bridge"},
                    "status": "inProgress",
                },
            },
        )

        rpc({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-11-25"}})
        tools_res = rpc({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})
        call_res = call(
            {
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": {"name": "echo_tool", "arguments": {"msg": "hello-bridge"}},
            }
        )
        result_payload = call_res.get("result") or {}
        completed = {
            "type": "mcpToolCall",
            "id": item_id,
            "server": "flux",
            "tool": "echo_tool",
            "arguments": {"msg": "hello-bridge"},
            "status": "completed",
            "result": result_payload,
            "error": None,
        }
        recorded.append(completed)
        self.notify("item/completed", {"threadId": tid, "turnId": turn_id, "item": completed})
        tool_count = len((tools_res.get("result") or {}).get("tools") or [])
        first_text = ((result_payload.get("content") or [{}])[0]).get("text", "")
        self._emit_agent_message(tid, turn_id, f"mcp({tool_count}):{first_text}", recorded)
        proc.stdin.close()
        proc.wait(timeout=5)


def main() -> int:
    argv = sys.argv[1:]
    if argv and argv[0] == "--mcp-bridge" and len(argv) >= 2:
        run_mcp_bridge(argv[1])
        return 0

    log_launch(argv)

    if argv and argv[0] == "--version":
        print("codex-cli 0.178.0")
        return 0

    if argv and argv[0] == "app-server":
        FakeAppServer().run()
        return 0

    print("fake-codex: unknown args:", argv, file=sys.stderr)
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
