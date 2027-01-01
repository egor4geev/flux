#!/usr/bin/env python3
"""Small, deterministic DAP target for Flux integration tests and window scenarios."""
import argparse
import json
import os
import queue
import re
import socket
import subprocess
import sys
import threading
import time


recording = threading.Lock()


def record(text):
    """Adapters of one session write one file at once, and appending isn't atomic on Windows."""
    if not options.log:
        return
    with recording, open(options.log + ".lock", "ab") as lock:
        while os.name == "nt":
            import msvcrt
            try:
                # The waiting kind of lock looks again only in a second.
                msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
                break
            except OSError:
                time.sleep(0.001)
        with open(options.log, "ab") as file:
            file.write((text + "\n").encode())


def logged(text):
    with open(options.log, encoding="utf-8") as file:
        return text in file.read()


def read_messages(stream, messages):
    try:
        while True:
            header = stream.readline()
            if not header:
                return
            if header.lower().startswith(b"content-length:"):
                size = int(header.split(b":")[1])
                while stream.readline().strip():
                    pass
                messages.put(json.loads(stream.read(size)))
    finally:
        messages.put(None)


def variable(name, value, kind="int", ref=0, **extra):
    return dict(name=name, value=str(value), type=kind, evaluateName=name,
                variablesReference=ref, **extra)


class Adapter:
    def __init__(self, sink):
        self.sink = sink
        self.seq = self.line = self.last_id = 0
        self.points = {}
        self.hits = {}
        self.scenario = options.scenario
        self.running = False
        self.filters = []
        self.pending = None
        self.held = None
        self.held_threads = None
        self.expired = []
        self.leaving = False

    def send(self, **packet):
        self.seq += 1
        data = json.dumps(dict(packet, seq=self.seq), ensure_ascii=False).encode()
        self.sink.write(b"Content-Length: %d\r\n\r\n" % len(data) + data)
        self.sink.flush()

    def event(self, event, **body):
        self.send(type="event", event=event, body=body)

    def reply(self, request, success=True, **body):
        self.send(type="response", request_seq=request["seq"], command=request["command"],
                  success=success, body=body)

    def output(self, text, category="stdout"):
        if self.scenario.startswith("shared-"):
            # As LLDB on Windows, with a character in two parts.
            stream = sys.stdout.buffer if category == "stdout" else sys.stderr.buffer
            data = text.encode()
            for part in (data[:1], data[1:]):
                stream.write(part)
                stream.flush()
                time.sleep(0.01)
            return
        self.event("output", output=text, category=category)

    def initialize(self, req, args):
        if self.scenario == "silent-init":
            return
        assert args["clientID"] == "flux" and args["pathFormat"] == "path"
        assert args["linesStartAt1"] and args["columnsStartAt1"]
        assert args["supportsStartDebuggingRequest"] and not args["supportsRunInTerminalRequest"]
        full = self.scenario != "limited"
        self.reply(req, supportsConfigurationDoneRequest=self.scenario != "legacy", supportsLogPoints=full,
                   supportsConditionalBreakpoints=full, supportsHitConditionalBreakpoints=full,
                   supportsTerminateRequest=not self.scenario.startswith("silent-"),
                   supportsExceptionInfoRequest=True,
                   exceptionBreakpointFilters=[{"filter": "uncaught", "label": "Uncaught", "default": True}])

    def launch(self, req, args):
        self.scenario = args.get("scenario", self.scenario)
        if "url" in args:
            record("url "+args["url"]+" "+args["nested"][0]["url"])
        if self.scenario == "no-browser":
            os._exit(1)
        if self.scenario == "refuse":
            self.reply(req, False, error=dict(id=1, format="Cannot open {file}", variables={"file": "demo"}))
            return
        if self.scenario == "silent-launch":
            self.output("launch pending\n")
            return
        self.program = os.path.realpath(args["program"])
        with open(self.program, encoding="utf-8", errors="replace") as file:
            self.lines = file.read().splitlines()
        self.exit_code = int(args.get("exitCode", 0))
        self.entry = args.get("stopOnEntry", False)
        if self.scenario == "grandchild":
            process = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(60)"],
                                       stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                                       stderr=subprocess.DEVNULL, start_new_session=os.name != "nt")
            record("pid %d" % process.pid)
        if self.scenario == "late":
            self.reply(req)
        else:
            self.pending = req
        self.event("initialized")

    def configured(self, req):
        if req:
            self.reply(req)
        if self.pending:
            self.reply(self.pending)
        if self.scenario in ("crash", "shared-crash"):
            print("simulated failure", file=sys.stderr, flush=True)
            os._exit(7)
        if self.scenario == "noise":
            self.sink.write(b"noise\r\nContent-Length: 3\r\n\r\nbad")
            self.event("unfamiliar")
            self.send(type="request", command="unsupported", arguments={})
            self.send(type="request", command="runInTerminal", arguments={})
        addresses = {
            "webpack": "Loopback: http://localhost:8080/, http://[::1]:8080/",
            "dot": "Server started at http://127.0.0.1:3000.",
            "paren": "ready (http://127.0.0.1:3000)",
            "args": "http://localhost:2000/",
        }
        if self.scenario in addresses:
            if self.scenario == "args":
                self.output("--api=http://localhost:4999/api\n", "console")
            self.output(addresses[self.scenario] + "\n", "stderr" if self.scenario == "webpack" else "stdout")
            self.send(type="request", command="startDebugging",
                      arguments=dict(request="launch", configuration=dict(scenario="idle", program=self.program)))
            return
        if self.scenario in ("site", "site-split"):
            if self.scenario == "site":
                self.output("http://localhost:\x1b[1m5173\x1b[22m/app\n")
            else:
                self.output("https://0.0.")
                self.output("0.0:4173/app\n")
            self.output("http://localhost:9000/ignored\n")
            return
        if self.scenario == "site-close":
            self.output("page closed\n")
            self.event("exited", exitCode=0)
            self.event("terminated")
            return
        if self.scenario == "closing":
            self.event("exited", exitCode=5)
            time.sleep(0.02)
            self.output("final summary\n")
            self.event("terminated")
            return
        if self.scenario == "group":
            self.event("output", group="start", output="header\n")
            self.output("a")
            self.output("b\nc\n")
            self.event("output", group="startCollapsed", output="inner\n")
            self.output("d\n")
            self.event("output", group="end", output="done\n")
            self.event("output", group="end", output="end\n")
        if self.scenario == "broken-child":
            self.send(type="request", command="startDebugging",
                      arguments=dict(request="attach", configuration=dict(scenario="refuse")))
            return
        if self.scenario == "connect":
            listener = socket.socket()
            listener.bind(("127.0.0.1", 0))
            listener.listen()
            addr = dict(host="127.0.0.1", port=listener.getsockname()[1])

            def accept_child():
                with listener:
                    connection, _ = listener.accept()
                    record("child connected")
                    client(connection)

            threading.Thread(target=accept_child, daemon=True).start()
            config = dict(program=self.program, scenario="child", connect=addr)
            self.send(type="request", command="startDebugging",
                      arguments=dict(request="attach", configuration=config))
            return
        if self.scenario == "unreachable":
            self.send(type="request", command="startDebugging",
                      arguments=dict(request="attach", configuration=dict(connect=dict(host="127.0.0.1", port=1))))
            record("connecting")
            return
        if self.scenario == "single":
            self.send(type="request", command="startDebugging",
                      arguments=dict(request="launch", configuration=dict(scenario="idle", program=self.program)))
            return
        if self.scenario == "silent-family":
            # As js-debug: the parent hears of the end, and nobody answers after it.
            self.send(type="request", command="startDebugging", arguments=dict(
                request="launch", configuration=dict(program=self.program, scenario="silent-child")))

            def follow():
                while not logged("child ended"):
                    time.sleep(0.01)
                self.event("terminated")

            threading.Thread(target=follow, daemon=True).start()
            return
        if self.scenario == "silent-child":
            self.output("last words\n")
            self.event("exited", exitCode=0)
            self.event("terminated")
            record("child ended")
            return
        if self.scenario == "silent-start":
            record("started without a word")
            return
        if self.scenario in ("children", "stuck-parent"):
            for name in ("alpha", "beta"):
                config = dict(program=self.program, scenario="child", name=name)
                self.send(type="request", command="startDebugging",
                          arguments=dict(request="launch", configuration=config))
            return
        if self.scenario == "burst":
            self.output("1234567890\n" * 25000 + "LAST LINE\n")
        if self.scenario == "flood":
            for _ in range(200):
                self.output("0123456789\n" * 1000)
        if self.scenario == "shared-output":
            # The program has the input of the adapter, too: there must be an end to it.
            self.output(sys.stdin.read())
        self.output("started\n")
        self.output("diagnostic\n", "stderr")
        if self.entry:
            self.line = 1
            self.stop("entry")
        else:
            self.running = self.scenario != "idle"

    def set_points(self, req, args):
        path = args["source"]["path"]
        items = args["breakpoints"]
        self.points[path] = items
        record("points %d" % len(items))
        answers = []
        for point in items:
            self.last_id += 1
            point["id"] = self.last_id
            answers.append(dict(id=self.last_id, verified=self.scenario not in ("move", "provisional"),
                                line=point["line"]))
            if self.scenario == "provisional":
                answers[-1]["message"] = "breakpoint.provisionalBreakpoint"
        self.reply(req, breakpoints=answers)
        if self.scenario == "move":
            for item in answers:
                item.update(verified=True, line=item["line"] + 1)
                self.event("breakpoint", reason="changed", breakpoint=item)

    def matches(self, point):
        condition = point.get("condition", "true").replace(" ", "").lower()
        if condition not in ("true", "line==%d" % self.line):
            return False
        key = point["id"]
        count = self.hits[key] = self.hits.get(key, 0) + 1
        hit = re.fullmatch(r"(>=|==|%|>|<=|<)?\s*(\d+)", point.get("hitCondition", ">=1"))
        if not hit:
            return False
        n = int(hit[2])
        return {None: count == n, "==": count == n, ">=": count >= n, ">": count > n,
                "<": count < n, "<=": count <= n, "%": n > 0 and count % n == 0}[hit[1]]

    def stop(self, reason, **extra):
        self.running = False
        if self.scenario == "slow-threads":
            self.event("stopped", reason=reason, allThreadsStopped=True, **extra)
        else:
            self.event("stopped", reason=reason, threadId=1, allThreadsStopped=True, **extra)

    def advance(self, step=False):
        self.line += 1
        if self.line > len(self.lines):
            self.running = False
            if self.scenario == "shared-output":
                self.output("до свид")
            if self.scenario in ("terminated", "reverse-exit"):
                self.event("terminated")
            if self.scenario != "terminated":
                self.event("exited", exitCode=self.exit_code)
            if self.scenario not in ("terminated", "reverse-exit", "exited"):
                self.event("terminated")
            return
        if step:
            self.stop("step")
            return
        if self.scenario == "exception" and self.line == 1 and "uncaught" in self.filters:
            self.stop("exception", text="DemoError")
            return
        for point in self.points.get(self.program, []):
            if point["line"] != self.line or not self.matches(point):
                continue
            if "logMessage" in point:
                def substitute(match):
                    return self.value(match[1]) or "?"
                self.output(re.sub(r"\{([^{}]+)\}", substitute, point["logMessage"]) + "\n", "console")
            else:
                self.stop("breakpoint", hitBreakpointIds=[point["id"]])
                return

    def stack(self, req, args):
        frames = [
            dict(id=i, name=name, source=dict(path=self.program), line=max(1, self.line), column=1)
            for i, name in enumerate(("tick", "run", "main", "runtime"))]
        frames[-1].update(source={"name": "runtime"}, presentationHint="subtle")
        start = args["startFrame"]
        if self.scenario == "slow-stack":
            self.held = (req, frames)
            return
        if self.scenario == "canceled-stack" and start:
            self.expired.append(req)
            record("stack held")
            return
        self.reply(req, stackFrames=frames[start:start + args["levels"]], totalFrames=4)

    def variables(self, args):
        ref = args["variablesReference"]
        if ref == 1:
            return [variable("line", self.line), variable("greeting", "Привет 🌍", "str"),
                    variable("point", "{…}", "Point", 4), variable("items", "[2500]", "list", 5,
                    indexedVariables=2500), variable("long", "🌍" * 5120, "str"),
                    variable("lazy", "…", "getter", 6, presentationHint={"lazy": True})]
        if ref == 4:
            return [variable("x", self.line), variable("inner", "{…}", "Inner", 7)]
        if ref == 5:
            start = args.get("start", 0)
            return [variable("[%d]" % n, n) for n in range(start, min(2500, start + args.get("count", 2500)))]
        return [variable({2: "count", 3: "PC", 6: "result", 7: "y"}.get(ref, "value"), 42)]

    def value(self, expression):
        if re.fullmatch(r"-?\d+(\.\d+)?", expression):
            return expression
        return {"line": str(self.line), "point.x": str(self.line), "count": "42",
                "greeting": "Привет 🌍", "point": "{…}", "items": "[2500]"}.get(expression)

    def handle(self, req):
        cmd = req["command"]
        args = req.get("arguments", {})
        if req["type"] == "response":
            if not req["success"] and req.get("message"):
                record("reverse message")
            record("reverse %s %s" % (cmd, req["success"]))
            return
        if self.scenario == "slow-points" and cmd == "setBreakpoints" and self.line and not req.get("late"):
            # As js-debug: it sets them while it takes the next requests.
            threading.Timer(0.1, self.messages.put, [dict(req, late=True)]).start()
            return
        record(cmd)
        if self.scenario == "silent-points" and cmd == "setBreakpoints" and self.line:
            return
        if self.scenario == "expired" and (cmd == "scopes" or self.expired and cmd in ("threads", "stackTrace")):
            self.expired.append(req)
            if cmd == "scopes":
                self.event("thread", reason="started", threadId=2)
            return
        if cmd == "initialize":
            self.initialize(req, args)
        elif cmd in ("launch", "attach"):
            self.launch(req, args)
        elif cmd == "setBreakpoints":
            self.set_points(req, args)
        elif cmd == "setExceptionBreakpoints":
            self.filters = args["filters"]
            self.reply(req)
            if self.scenario == "legacy" and self.pending:
                self.configured(None)
        elif cmd == "configurationDone":
            self.configured(req)
        elif cmd == "threads":
            if self.scenario in ("single", "silent-start", "silent-family"):
                self.reply(req, threads=[])
            elif self.scenario == "refused-threads":
                self.reply(req, False, error=dict(id=1, format="disconnected unexpectedly"))
            elif self.scenario == "slow-threads":
                self.held_threads = req
            else:
                threads = [dict(id=1, name="main"), dict(id=2, name="worker")]
                if self.scenario.startswith("interrupt-"):
                    threads.append(dict(id=3, name="third"))
                self.reply(req, threads=threads)
        elif cmd == "stackTrace":
            self.stack(req, args)
        elif cmd == "exceptionInfo":
            self.reply(req, exceptionId="DemoError", description="Bad input", breakMode="always")
        elif cmd == "scopes":
            self.reply(req, scopes=[dict(name=name, presentationHint=name.lower(),
                variablesReference=i, expensive=i == 3)
                for i, name in enumerate(("Locals", "Arguments", "Registers"), 1)])
        elif cmd == "variables":
            if self.scenario != "silent-variables":
                self.reply(req, variables=self.variables(args))
        elif cmd == "evaluate":
            if self.scenario == "single":
                self.reply(req, False)
                return
            expr = args["expression"]
            if expr == "release" and self.held:
                held, frames = self.held
                self.reply(held, stackFrames=frames, totalFrames=4)
            if expr == "release" and self.held_threads:
                self.reply(self.held_threads, threads=[dict(id=1, name="main"), dict(id=2, name="worker")])
            if expr == "release-step":
                self.advance(True)
            if expr == "rename":
                self.event("process", name="renamed")
            if expr == "invalidate":
                self.event("invalidated")
            if expr == "silent":
                return
            value = self.value(expr)
            if expr == "items":
                self.reply(req, result=value, variablesReference=5, indexedVariables=2500)
            elif value is None:
                self.reply(req, False, error=dict(id=2, format="Unknown expression"))
            else:
                self.reply(req, result=value, variablesReference=4 if expr == "point" else 0)
        elif cmd in ("next", "stepIn", "stepOut", "continue", "pause"):
            if self.scenario == "expired":
                self.reply(req, allThreadsContinued=True)
                for old in self.expired:
                    self.reply(old, False)
                self.output("sent refusals\n")
                return
            if self.scenario == "canceled-stack":
                for old in self.expired:
                    self.reply(old, False, error=dict(id=3, format="Internal debugger error: canceled"))
                self.expired = []
            if self.scenario == "step-wait":
                self.event("continued", threadId=1, allThreadsContinued=False)
                self.reply(req)
                return
            if self.scenario.startswith("interrupt-"):
                self.reply(req, allThreadsContinued=False)
                self.event("stopped", reason=self.scenario[10:], threadId=3)
                return
            if self.scenario == "partial" and cmd == "continue":
                self.reply(req, allThreadsContinued=False)
                return
            self.reply(req, allThreadsContinued=True)
            if cmd == "pause":
                self.stop("pause")
            elif cmd == "continue":
                self.running = True
            else:
                self.advance(True)
        elif cmd in ("terminate", "disconnect"):
            record("terminateDebuggee %s" % args.get("terminateDebuggee"))
            silent = cmd == "disconnect" and self.scenario in (
                "stuck-parent", "stuck-end", "silent-family", "silent-child", "silent-start")
            if self.scenario != "stubborn" and not silent:
                self.reply(req)
                if cmd == "disconnect" and self.scenario == "shared-output":
                    # The last words may come after the answer, and the very last without an end.
                    sys.stdout.buffer.write("ания…".encode()[:-1])
                    sys.stdout.buffer.flush()
                    self.leaving = True
                    return False
                if cmd == "disconnect":
                    return True
                if self.scenario == "cleanup":
                    time.sleep(0.08)
                    self.output("cleanup finished\n")
                self.event("terminated")
                self.running = False
        else:
            self.reply(req, False)

    def serve(self, source):
        messages = self.messages = queue.Queue()
        threading.Thread(target=read_messages, args=(source, messages), daemon=True).start()
        while True:
            try:
                request = messages.get(timeout=0.005 if self.running else None)
            except queue.Empty:
                self.advance()
                continue
            if request is None and self.leaving:
                # As LLDB's: it ends when nobody can ask it any more.
                os._exit(0)
            if request is None or self.handle(request):
                return


def client(conn):
    with conn:
        conn.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        with conn.makefile("rb") as source, conn.makefile("wb") as sink:
            Adapter(sink).serve(source)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--port", type=int)
    parser.add_argument("--scenario", default="early")
    parser.add_argument("--log")
    options = parser.parse_args()
    record("pid %d" % os.getpid())
    if options.scenario == "shared-start":
        print("no debugger here", file=sys.stderr, flush=True)
        os._exit(1)
    if options.scenario == "shared-output":
        for number in range(4000):
            print("the adapter says a lot before it listens: %d" % number, file=sys.stderr, flush=True)
    if options.scenario == "slow-port":
        time.sleep(11)
    if options.port:
        with socket.socket() as listener:
            listener.bind(("127.0.0.1", options.port))
            listener.listen()
            while True:
                connection, _ = listener.accept()
                threading.Thread(target=client, args=(connection,), daemon=True).start()
    else:
        Adapter(sys.stdout.buffer).serve(sys.stdin.buffer)
        # Avoid finalizing the buffered stdin while the daemon reader owns it.
        os._exit(0)
