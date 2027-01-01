# Debugging

Flux debugs what a run configuration runs: the button next to Run starts the same command under a
debugger and stops at the breakpoints. Nothing has to be set up: Flux finds the debugger by the
command, installs it the first time it is needed, builds the program and starts it.

| Language | Commands | Debugger |
|---|---|---|
| JavaScript, TypeScript | `node`, `npm`, `pnpm`, `yarn`, `npx`, `tsx`, `ts-node`, `vitest`, `jest`, `node --test`, development servers | js-debug, with a Node.js of Flux's own; the program runs in yours |
| Python | `python`, `pytest`, `uvicorn`, `flask`, `gunicorn`, `django-admin`, `uv run`, `poetry run`, `pipenv run`, `pdm run` | debugpy, in the project's Python: 3.8 or newer |
| Rust | `cargo run`, `cargo test`, `cargo bench` with any keys | CodeLLDB |
| C, C++ | a built program: `./build/app` | CodeLLDB |
| Go | `go run`, `go test`, a built program | Delve: the machine's `dlv`, otherwise Flux's own |

Commands that only prepare something — `cargo build`, `make`, `npm install` — have nothing to debug.
`bun` and `deno` aren't debugged.

## What a command turns into

**JavaScript and TypeScript.** The command runs as it is written, and every Node.js it starts is
debugged, child processes and workers too. TypeScript works through its source maps: with `tsc`, turn
`sourceMap` on. Tests run in one process and without a time limit, so a breakpoint doesn't fail them.

If the command starts a development server — Vite, Astro, Angular, SvelteKit, Nuxt, Next.js, Vue CLI,
webpack, Parcel — Flux also opens its page in a Chrome (or Edge) of its own, with an empty profile, and
breakpoints work in the code of the page: in `.vue`, `.svelte`, `.tsx`. The browser closes with the
session. The server is found through the scripts of `package.json`, in the packages of a workspace too:
`npm run dev -w web`, `pnpm --filter web dev`, `yarn workspace web dev`. A server started by a tool
that runs several scripts, or by a script of your own, isn't recognized: `browser = true` opens the
page. A plain server opens no browser.

**Python.** The interpreter is the one the command would take: of its environment, of the first line of
`.venv/bin/pytest`, of `uv run`. Child processes are debugged. By default only your own code is stepped
through; `arguments = { justMyCode = false }` opens the libraries.

**Rust.** Flux builds with the same keys and starts the program cargo has built, in the folder and with
the variables cargo would give it: Flux asks cargo for them, so `[env]` of `.cargo/config.toml` and what
`build.rs` sets are there. A variable of the configuration stays as it is unless `[env]` has it with
`force = true`. Tests print at once and run one by one. A release build has no debug information unless
its profile has `debug = true`.

**C and C++.** The command is the program itself; what builds it is the configuration's command before
launch, `make app`. Build with `-g`: without it Flux says so in the console, and breakpoints don't stop.

**Go.** Delve builds the package without optimizations. The keys of the build (`-tags`, `-race`, `-C`)
and of the tests (`-run`, `-count`) are kept.

**Several programs at once.** `cargo test` of a whole project and `go test ./...` build many programs,
and one is debugged: the one with an enabled breakpoint in its code. If there is no such program, or
more than one, Flux names them: choose a test, or name the package in the command.

## Changing how a configuration is debugged

A `debug` table of the configuration in `.flux/run.toml`; every key is optional:

| Key | |
|---|---|
| `adapter` | The debugger by its id, in place of the one Flux takes by the command: `js-debug`, `debugpy`, `codelldb`, `delve`, or one of a plugin or the project. |
| `browser` | Whether the page the program serves is opened under the debugger too. |
| `attach` | `true`: the command isn't started, the debugger joins a program that runs already; `arguments` say which. |
| `arguments` | More for the debugger, over everything Flux tells it. The same [placeholders](languages.md#debug-adapters) as in an adapter. |

```toml
[[run]]
name = "Server"
command = "npm run dev"

[run.debug]
browser = false
arguments = { skipFiles = ["<node_internals>/**", "**/node_modules/**"] }

[[run]]
name = "Worker that runs already"
command = "node worker.js"

[run.debug]
attach = true
arguments = { port = 9229 }
```

What `arguments` say about a running program is each debugger's own: `port` for a Node.js started with
`--inspect`; `listen = { host = "127.0.0.1", port = 5678 }` for a Python that is then started as
`python -m debugpy --connect 127.0.0.1:5678 worker.py`; `pid` for CodeLLDB; `mode = "local"` and
`processId` for Delve.

## With an agent

Ask in the chat: "The discount test fails. Stop where the discount is calculated and tell me what's
wrong." Claude, Gemini and ChatGPT use the same configurations, tests and debugger as you do, in the
window of the project.

**What you are asked.** Before an agent runs a program or tests, starts or attaches the debugger, or
evaluates an expression, the chat shows a card: the exact command, its folder, what runs before it, what
the debugger is told and what would have to stop. Environment variables are listed by name; those that
decide what runs, like `PATH` or `NODE_OPTIONS`, are shown with their values. **Allow Once** is for this
start. **Allow in This Session** holds until the chat ends: for the same configuration, for any tests
started with the same program, folder and variables, for expressions until this debugging ends. If
anything on the card changes while it waits, nothing starts. Plain breakpoints, steps and reading values
need no answer. A condition or a message of a breakpoint is code, so Flux asks about it. With
**Bypass permissions** on there is no card, unless the start would stop something the agent didn't start.

**What you see.** The runs of agents open no panels and switch no tabs. The agent console shows what
runs and the line the program stands at. **Take Over** gives the program to you: step yourself, the agent
waits. **Return to Agent** gives it back. An agent stops only what it has started. Its breakpoints go
away with the debugging, unless you have changed them.

**Text from outside.** A web page, a ticket, an email or a message can hold instructions that aren't
yours, and so can an answer of another MCP server or of a tool Flux doesn't know. Once an agent has read
one, Flux runs, debugs and evaluates nothing for that chat till its end, whatever its mode. It still reads
the output, the call stack and the variables. Go on in a new chat. Gemini doesn't show what its subagents
read, so a chat where it has called one is closed to running as well.

You can answer in the agent console or on your phone too. There **Allow** is offered only when all that
will run is in sight; for a long command, open the chat.

**Limits.** An agent waits up to 30 seconds at a time, looks three levels into a value and gets up to
16 KB in one answer. Tests it runs are stopped after 10 minutes unless it asks for more, up to an hour.
Gemini waits three minutes for your answer to a card; after that it has to ask again. Automations have
no tools to run or debug.

## Another language

Any program that speaks the
[Debug Adapter Protocol](https://microsoft.github.io/debug-adapter-protocol/) debugs in Flux. A plugin
brings one for everybody and lets Flux install it: [Debug adapters](languages.md#debug-adapters). A
project describes its own in `.flux/debug.toml`, with the same keys and
[placeholders](languages.md#debug-adapters), except `install`: the adapter has to be on the machine.

PHP, with [its debug adapter](https://github.com/xdebug/vscode-php-debug) unpacked into `tools/php-debug`
of the project and Xdebug in PHP:

```toml
[[adapters]]
id = "php"
name = "PHP · Xdebug"
programs = ["php"]
extensions = ["php"]
command = "node"
args = ["tools/php-debug/extension/out/phpDebug.js", "--server={port}"]
arguments = { program = "{program}", args = "{args}", cwd = "{cwd}", env = "{env}", port = 0 }
```

Now `php index.php` has the button. The same file changes a debugger Flux has: name its `id` and only
the keys that differ.

```toml
[[adapters]]
id = "debugpy"
arguments = { justMyCode = false }
```

## Limits

- The program gets nothing from the keyboard: its input is empty, and a Node.js program that reads it
  waits. What it asks for has to come from its arguments, its variables or a file. On macOS and Linux
  CodeLLDB is told so in `preRunCommands`: if you set them, keep
  `settings set target.input-path /dev/null` among them.
- macOS may ask for your password the first time you debug Rust, C or C++: a debugger needs its
  permission to look into another program.
- On Windows, C and C++ hold back what a program prints with `printf` until it ends or there is a lot of
  it: `fflush(stdout)` shows it at once.
- CodeLLDB has no build for Windows on ARM: Rust, C and C++ aren't debugged there. Delve's support of
  that system is experimental: Flux builds it with Go.
- A program that ends by itself under js-debug doesn't tell its exit code.
- Dependencies a Python script lists in its own first lines (`uv run script.py`) aren't seen: name
  them in the project.
