#!/usr/bin/env python3
"""Exercise Flux MCP and mailbox delivery in disposable headless profiles.

Run after building with cargo build -p flux-app --features scenario. Words as arguments leave only
the runs with one of them in the name: `subagents-e2e.py read-test claude-claude`.
"""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import uuid

ROOT = Path(__file__).resolve().parents[1]
AGENTS = {"claude": "claude", "gemini": "acp", "chatgpt": "codex"}
# The parent reads the answer with Flux's tool, gets it from a command, stops the child by itself.
RACES = ("mid-test", "early-test", "batch-test", "second-test", "deny-test", "unread-test")
LEARNED = ("read-test", "command-test", "recall-test")


def profile(base, parent, child, theme="Night", lang="en", scale=1, cleanup="keep"):
    project = base / "demo"
    project.mkdir(parents=True)
    env = dict(os.environ, FLUX_LANG=lang, FLUX_DEFAULT_AGENT=parent, FLUX_SCENARIO_HEADLESS="1",
               FLUX_SCENARIO_BACKGROUND="1", FLUX_FAKE_DELEGATION=str(base / "events"),
               FLUX_FAKE_CHILD=child, FLUX_FAKE_CLAUDE="a_text", FLUX_AGENT_CACHE=str(base / "cache"),
               FAKE_ACP_STATE_DIR=str(base / "acp"), FAKE_CODEX_STATE_DIR=str(base / "codex"),
               FLUX_PLUGINS_HOME=str(base / "plugins"), FLUX_LOG_DIR=str(base / "logs"),
               FLUX_FLOWS_DIR=str(base / "flows"), FLUX_ANSWERS="0,1")
    for folder in ("plugins", "acp", "codex", "logs", "flows"):
        (base / folder).mkdir()
    for name in ("SETTINGS", "RECENT", "PROJECTS", "CLAUDE_SESSIONS", "AGENT_SESSIONS",
                 "AGENT_TITLES", "AGENT_CONSOLE", "CLAUDE_CONSOLE", "PLUGIN_SECRETS",
                 "COMMAND_USAGE", "CONTEXTS", "EMOJI_RECENT", "GIT_FAVORITES", "UPDATES"):
        env["FLUX_" + name + "_FILE"] = str(base / (name.lower() + ".json"))
    for agent, cli in AGENTS.items():
        key = {"claude": "CLAUDE", "gemini": "AGY", "chatgpt": "CODEX"}[agent]
        env["FLUX_" + key + "_PATH"] = str(ROOT / f"crates/flux-{cli}/fake/fake-{cli}.py")
    settings = {"agents": dict({a: {"enabled": True} for a in AGENTS}, default=parent,
                               subagent_worktree=cleanup, flux_tools=True),
                "notifications": {"do_not_disturb": True}, "appearance": {"sync_with_os": False, "theme": "Flux " + theme, "ui_scale": scale}}
    (base / "settings.json").write_text(json.dumps(settings))
    return env, project


def run(base, env, project, steps):
    env["FLUX_SCENARIO"] = steps + " END"
    env["FLUX_SCENARIO_OUT"] = str(base)
    before = (base / "settings.json").read_bytes()
    with (base / "stdout.log").open("w") as out, (base / "stderr.log").open("w") as err:
        proc = subprocess.Popen([str(ROOT / "target/debug/flux"), str(project)], env=env,
                                stdout=out, stderr=err, cwd=ROOT)
        try:
            for _ in range(600):
                if "END" in (base / "stdout.log").read_text().splitlines():
                    time.sleep(1)
                    break
                if proc.poll() is not None:
                    raise RuntimeError((base / "stderr.log").read_text()[-2000:])
                time.sleep(0.1)
            else:
                raise TimeoutError(steps)
        finally:
            proc.terminate()
            proc.wait(timeout=10)
    assert before == (base / "settings.json").read_bytes()
    return [json.loads(line) for line in (base / "events").read_text().splitlines()]


def exercise(base, parent, child, case):
    env, project = profile(base, parent, child)
    steps = f"wait:2000 hub:new:{project}:{case} "
    if case in RACES:
        env["FLUX_FAKE_RACE"] = case
        steps += "wait:5000 hub:sessions hub:transcript:1:12 hub:transcript:2:12"
    elif case == "stop-test":
        steps += "wait:850 hub:sessions hub:interrupt:2 wait:3500 hub:transcript:1:8 hub:transcript:2:8"
    elif case == "long-test":
        steps += "wait:5500 hub:transcript:1:30"
    elif case == "note-test":
        steps += "wait:1700 hub:sessions hub:send:1:private-note wait:4300 hub:transcript:1:10"
    elif case in LEARNED:
        steps += "wait:3500 hub:sessions hub:transcript:1:10 hub:transcript:2:10"
    else:
        steps += "wait:4600 hub:sessions hub:send:1:private-note wait:1300 hub:transcript:1:10"
    events = run(base, env, project, steps)
    prompts = [e["prompt"] for e in events if "prompt" in e]
    replies = [p for p in prompts if p.startswith("[Reply from subagent")]
    # Several replies can share a single parent turn.
    letters = sum(p.count("[Reply from subagent") for p in replies)
    followups = [p for p in prompts if p.startswith("[Follow-up from parent agent")]
    catalogs = [set(e["tools"]) for e in events if "tools" in e]
    names = {"spawn_agent", "send_agent_message", "list_subagents",
             "get_agent_status", "read_agent_messages", "interrupt_agent",
             "show_board", "update_board", "point_on_board", "ask_on_board",
             "show_progress", "board_snapshot", "board_dom", "board_errors", "reload_board",
             "send_remote_photo",
             # A read-only child runs and debugs nothing: it only looks at what goes on.
             "run_execute", "test_run", "run_stop", "debug_launch", "debug_attach", "debug_stop",
             "debug_set_breakpoint", "debug_remove_breakpoint", "debug_continue_or_step",
             "debug_evaluate"}
    log = (base / "stdout.log").read_text()
    assert "PROMPT " not in log
    if case in RACES:
        check_race(case, base, events, replies, followups)
        return
    assert len(catalogs) == 2 and catalogs[0] - catalogs[1] == names, catalogs
    assert "get_diagnostics" in catalogs[1] and catalogs[1].isdisjoint(names)
    assert sum("You are a level-2 subagent" in p for p in prompts) == 1
    assert sum("[Task from parent agent" in p for p in prompts) == 1
    errors = {e["tool"] for e in events if e.get("error")}
    assert errors == {"spawn_agent", "get_agent_status"}, errors
    if case == "stop-test":
        assert "HUB interrupt:2 Done" in log
        # The child finished successfully while its parent's mailbox was paused.
        assert "Reviewed the changes. All checks passed." in log
        assert not replies, replies
    elif case in LEARNED:
        # The parent knows the outcome already: a letter would only start one more turn.
        assert "The report is taken." in log
        assert not replies, replies
        read = [e["output"] for e in events if e.get("tool") == "read_agent_messages"]
        assert ("All checks passed." in json.dumps(read)) == (case == "read-test"), read
        assert case == "recall-test" or "All checks passed." in log, log
    elif case == "long-test":
        # No exchange is too long: every letter arrives, nothing waits for an approval.
        assert len(followups) == 10 and letters == 11, prompts
        assert sum(p.count("Follow-up completed.") for p in replies) == 10, replies
        assert sum(p.count("Reviewed the changes.") for p in replies) == 1, replies
        assert all(p.endswith(f"Check item {i}.") for i, p in enumerate(followups, 1))
    elif case == "note-test":
        # The user wrote into the child's chat during the parent's task: its answer is still owed.
        assert "state: Working" in log and "HUB send:1:private-note Done" in log
        assert len(followups) == 1 and letters == 2, prompts
        assert "Reviewed the changes." in replies[0] and "Follow-up completed." in replies[-1], replies
        assert not any("Private response." in r for r in replies), replies
    else:
        assert len(followups) == 1 and letters == 2, prompts
        assert "Private response." in log and not any("Private response." in r for r in replies)
        assert any(e.get("tool") == "send_agent_message" and e["output"]["status"] == "queued"
                   for e in events)
        assert any(e.get("tool") == "get_agent_status" and not e["error"]
                   and e["output"]["queue_len"] == 1 for e in events)


def check_race(case, base, events, replies, followups):
    if case in ("mid-test", "early-test"):
        page = next(e["page"] for e in events if "page" in e)
        entry = page["messages"][0]
        assert page["status"] == "working" and entry["partial"] and entry["index"] == 1, page
        assert '"путь"' in entry["text"] and "C:\\src" in entry["text"], entry
        saved = json.loads((base / "agent_console.json").read_text())
        assert any(p.get("receipts") for p in saved["projects"].values()), saved
        if case == "mid-test":
            assert len(replies) == 1 and replies[0].split("]\n\n", 1)[1].strip() == "Unread suffix.", replies
        else:
            assert "Unread suffix." in entry["text"] and not replies, replies
    elif case == "batch-test":
        assert len(replies) == 1 and replies[0].count("[Reply from subagent") == 2, replies
        assert replies[0].count("All checks passed.") == 2
    elif case == "deny-test":
        assert len(followups) == 1 and "read-only mode" in followups[0], followups
        assert len(replies) == 1 and "Follow-up completed." in replies[0], replies
    else:
        assert len(replies) == 1 and '"путь"' in replies[0] and "Unread suffix." in replies[0], replies
        if case == "second-test":
            assert "Follow-up completed." in replies[0], replies


def restart_before_delivery(base):
    """Stop Flux after reading, then replay the same CLI session and answer on a fresh process."""
    env, project = profile(base, "claude", "gemini")
    env.update(FLUX_FAKE_REPLAY_ID=str(uuid.uuid4()), FLUX_FAKE_RACE="restart")
    before = run(base, env, project, f"wait:2000 hub:new:{project}:early-test wait:3100")
    assert any(e.get("page", {}).get("status") == "working" for e in before), before
    assert not any(e.get("prompt", "").startswith("[Reply from") for e in before)
    saved = json.loads((base / "agent_console.json").read_text())
    assert any(env["FLUX_FAKE_REPLAY_ID"] in p.get("receipts", {}) for p in saved["projects"].values())
    env["FLUX_FAKE_RACE"] = "replay"
    after = run(base, env, project, f"wait:2000 hub:new:{project}:unread-test wait:4500 hub:sessions")
    replay = after[len(before):]
    assert any("[Task from" in e.get("prompt", "") for e in replay), replay
    assert any(e.get("output", {}).get("status") == "finished" for e in replay
               if e.get("tool") == "get_agent_status"), replay
    assert not any(e.get("prompt", "").startswith("[Reply from") for e in replay), replay


def new_window(base, agent):
    """A plugin's new chat in a project no window has: the answer and the turn's end reach it."""
    env, project = profile(base, agent, agent)
    other = base / "other"
    other.mkdir()
    # Told as it is said: no Flux tools, no subagents.
    del env["FLUX_FAKE_DELEGATION"]
    env["FLUX_HUB_LOG"] = str(base / "hub.log")
    (base / "events").touch()
    run(base, env, project, f"wait:2500 hub:new:{other}:hello wait:4000 hub:send:1:again wait:2500")
    heard = (base / "hub.log").read_text().splitlines()
    answers = [line for line in heard if "\tText {" in line and "done: true" in line]
    ends = [line for line in heard if "\tTurnEnded {" in line]
    assert len(answers) >= 2 and len(ends) == 2, "\n".join(heard)


def main():
    with tempfile.TemporaryDirectory(prefix="flux-mailbox-") as directory:
        if len(sys.argv) == 1 or any(word in "restart-test" for word in sys.argv[1:]):
            restart_before_delivery(Path(directory).resolve() / "restart-test")
            print("PASS restart-test", flush=True)
        for agent in AGENTS:
            name = f"{agent}-new-window"
            if len(sys.argv) > 1 and not any(word in name for word in sys.argv[1:]):
                continue
            base = Path(directory).resolve() / name
            try:
                new_window(base, agent)
            except Exception:
                for file in ("stdout.log", "stderr.log"):
                    print((base / file).read_text()[-2500:], file=sys.stderr)
                raise
            print("PASS", name, flush=True)
        for i, parent in enumerate(AGENTS):
            for child in AGENTS:
                cases = ["review"]
                if child == list(AGENTS)[(i + 1) % len(AGENTS)]:
                    cases.extend(["stop-test", "long-test", "read-test", "recall-test", "note-test"])
                    # Only the fake Claude runs commands of its own.
                    if parent == "claude":
                        cases.append("command-test")
                        cases.extend(RACES)
                for case in cases:
                    name = f"{parent}-{child}-{case}"
                    if len(sys.argv) > 1 and not any(word in name for word in sys.argv[1:]):
                        continue
                    base = Path(directory).resolve() / name
                    try:
                        exercise(base, parent, child, case)
                    except Exception:
                        for file in ("stdout.log", "stderr.log", "events"):
                            if (base / file).exists():
                                print((base / file).read_text()[-2500:], file=sys.stderr)
                        raise
                    print("PASS", name, flush=True)


if __name__ == "__main__":
    main()
