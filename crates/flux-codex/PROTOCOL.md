# Codex app-server protocol for Flux

Observed on macOS with Codex CLI 0.178.0 on 2026-12-16. The first six traces use a
disposable, signed-out home. Ten additional excerpts cover authenticated ChatGPT sessions
in scratch projects. They describe this build and account, so discover capabilities at runtime.

## Reproducing the checks

- Inspect the installed CLI with `codex --version` and `codex app-server generate-json-schema --out DIR`.
  Generate a second tree with `--experimental` to distinguish optional inputs.
- Run `cargo test --locked -j 1 -p flux-codex --test protocol -- --test-threads=1` from the
  workspace. These checks parse the recordings offline. They never start a model or execute commands.
- Each line in `tests/fixtures/*.jsonl` wraps one stdio message as `{"from":"client"|"server","message":…}`.
  The wrapper is for tests only. Each trace stands alone. IDs, local paths, the client fingerprint,
  instructions, skill metadata and cursors have been masked or shortened. Captures omit unrelated
  notifications. Only the catalog trace includes the client's one-way initialized notification.
  The list, plan and MCP traces are excerpts. A solid blue 32×32 PNG is the only embedded image.
  The generated image and revised prompt are replaced with a tiny sample and a short description.
  Never replay fixture commands against a user's project or persist real private conversations.

## Signed-out probes

### Startup and discovery — catalog.jsonl

Launch `codex app-server --stdio`. Write one JSON object per line, with no Content-Length framing
and no jsonrpc member. Send `initialize` with clientInfo (name, title, version), wait for its
result, then notify `initialized`. Correlate responses by ID. A message with method and ID is a
server request. Notifications and responses can interleave. Drain stderr separately.

`account/read` with refreshToken=false returned account=null and requiresOpenaiAuth=true.
`model/list` still returned models. The separate default-page query returned 12 entries.
Read supportedReasoningEfforts, defaultReasoningEffort, inputModalities and isDefault per model.
Use nextCursor for pagination. Do not infer access or pin the fast/strong classes from this list.
`account/rateLimits/read` returned -32600. Missing quotas must remain unknown.
`skills/list` groups results by cwd (six skills before redaction).
`permissionProfile/list` returned three profiles. A discovered profile does not select it.

### Persistent history — history.jsonl and list.jsonl

`thread/start` returned a thread with historyMode=paginated and a rollout path. The probe set
cwd explicitly, requested read-only access and disabled interactive approvals for its synthetic inputs.
Use the session's configured policy in Flux. Rename using `thread/name/set` and observe
`thread/name/updated`. An immediate list after a shell-only turn was empty. A separate
thread with a user message was visible by cwd and ID. Keep the start result until discovery catches up.

`thread/shellCommand` acknowledged a fixed, harmless printf command with an empty result.
Output arrived through item/commandExecution/outputDelta and item/completed. The terminal
turn/completed carried itemsView=notLoaded. Preserve accumulated items.
The local schema says this method runs outside the thread sandbox. Reserve it for explicit
user commands. Never use it to execute model-proposed actions.

Read metadata with `thread/read`, then page `thread/turns/list` and `thread/items/list`.
The latter returns rows containing turnId and item. The server emitted deprecationNotice
for includeTurns=true and again on resume with full history. Use `thread/resume` with
excludeTurns=true after `thread/unsubscribe`, as in list.jsonl. Preserve pagination cursors.
`thread/revert` with beforeTurnId removed the selected turn from persisted history.
It does not undo filesystem edits. `thread/delete` removed the test thread, and the following
read failed with -32600. Never delete an unrelated thread as part of a probe.

### Ephemeral turns — turn.jsonl and plan.jsonl

`thread/start` with ephemeral=true returned path=null. A metadata read during the session
worked. The test ID was absent from thread/list and no corresponding rollout was found.
A separate marker check found no literal marker or image data URI in the small files inspected
under the temporary home. This does not establish zero disk writes. The CLI creates databases
and logs. See the authenticated image probes below
for a confirmed write outside the rollout.

`turn/start` accepted text and an image URL (data URI) and emitted a userMessage.
Use the returned turn.id as expectedTurnId for `turn/steer` and turnId for `turn/interrupt`.
Steering returned the same ID. Interrupt was acknowledged before turn/completed with
status=interrupted. Another run returned -32600 for an inactive turn. Reconcile with
terminal events before retrying. An ephemeral single turn is a candidate for one-shot requests.

The default handshake rejected thread/start.dynamicTools with -32600. With experimentalApi=true,
thread/start accepted a function spec, and turn/start accepted collaborationMode with mode=plan
and settings.model and settings.reasoning_effort. A settings update followed. The stream failed
at DNS lookup. An error notification with willRetry=true is nonterminal. The authenticated probes below
cover plan output, dynamic tool invocation and proxy routing.

### MCP — mcp.jsonl

The probe configured mcp_servers.flux on the local server with the installed Flux 0.8.1
executable, args containing `--mcp-bridge` and a temporary FIFO endpoint, and a one-use
FLUX_MCP_TOKEN in the subprocess environment. A test host behind the real bridge answered
discovery, initialization, tools/list and tools/call. The explicit `mcpServer/tool/call`
request for flux/probe returned flux-ok with isError=false. This tests the relay independently
of model tool selection or a live plugin. Keep the bridge credential out of logs, fixtures
and command-line arguments. Prefer this transport until dynamic tool parity is established.

## Authenticated probes

### Catalog, usage and streaming — vision.jsonl

The authenticated catalog had nine entries on one page, compared with twelve offline.
Effort lists varied by model. Both primary and secondary limits were present (300 and
10,080 minutes). Use windowDurationMins and resetsAt rather than a fixed ordering.
Read account/rateLimits/updated independently of thread/tokenUsage/updated.
The probe deliberately omits account identifiers, plan, limits and skill paths.
A loopback CONNECT proxy observed connections with HTTPS_PROXY alone and ALL_PROXY
alone. Both runs read limits successfully.

An ephemeral one-shot turn identified the blue PNG correctly. Agent message deltas
assembled to the completed message. A terminal turn can also repeat the item, so
deduplicate by ID. Usage includes last and total counts. Even with summary requested,
two tested models returned no item/reasoning/summaryTextDelta. Render a summary only
when present. A standalone ephemeral thread is sufficient for a one-shot question.

### Edits and approvals — changes.jsonl, allowed.jsonl, denied.jsonl

The authenticated persistent session appeared in the list after a user turn, retained
its name, resumed, and accepted thread/revert. **All four filesystem changes remained
after revert.** Reverse application to a separate copy restored the original files
byte for byte, including Cyrillic and emoji. The observed item-level changes were:

| kind.type | path | diff |
| --- | --- | --- |
| add | New file | Full new text |
| delete | Removed file | Full old text |
| update | Existing file | Unified hunks without file headers |
| update with kind.move_path | Old path, destination in move_path | Hunks followed by a blank separator and a Moved to line |

For the captured rename, strip only the exact suffix matching the structured destination
(`\n\nMoved to: <destination>`). Read the after-image at the destination. Check hunk
context against a snapshot, handle mismatches explicitly and never infer creation from
a missing original. The turn/diff/updated aggregate can recur. Avoid applying both sources.

With read-only sandbox, untrusted approvals and user review, item/started preceded
the file and command requests. Reply with the **request** ID (zero is valid), correlate
the card by itemId, and dismiss on serverRequest/resolved. The test only accepted the
exact scratch-file creation and a fixed printf once. In the decline run, the file was
absent and the command did not run. Both item/completed records said declined and the
file item still contained the proposed changes. Record edits only for completed success.
Respect availableDecisions, and treat item/permissions/requestApproval as a separate
scoped grant. No persistent permission was granted.

### Questions, goals and child sessions

- interactive.jsonl records a blocking item/tool/requestUserInput. Map question IDs to
  arrays of selected answers. The observed plan arrived as item/plan/delta and a plan
  item with the complete text. The experimental collaborationMode used mode=plan.
  inline-question.jsonl is a second form: an agentMessage with delivery=async and
  questions. It had no request ID and the turn stayed open until interrupted.
- A paused goal could be set, read and cleared on a persistent thread. An ephemeral
  thread rejected thread/goal/set with -32600. The update_plan tool was unavailable
  in the dynamic tool probe. Do not equate goals, plan items and task lists.
- subagent.jsonl records one child in a persistent thread with multi_agent_v2 enabled.
  The child replied CHILD_OK and its turn ended before the parent turn. Route by threadId
  and turnId. Match subAgentActivity started/completed by agentThreadId, since the items
  have different IDs. A collabAgentToolCall wait may have empty receiverThreadIds.
  The earlier ephemeral probe did not spawn a child. These runs differ in both settings.

### Tools — flux-tool.jsonl and dynamic-tool.jsonl

The model called list_scratch through the installed Flux 0.8.1 stdio relay and the
shared Rust McpBridgeServer. A temporary read-only handler used flux_fs::list_dir
on the scratch directory. The model reproduced the returned filenames. This exercises
the actual bridge with a test tool, without opening a GUI or touching a user's plugin.
The experimental function took a different path through item/tool/call. The client
returned success and inputText contentItems, and the final dynamicToolCall contained
the test marker. Keep MCP as the shared implementation for existing Flux tools.

### Approval of MCP tools

Probed on 2027-01-01 with the real CLI 0.178.0, a small stdio server named `flux` and an ephemeral
thread; no fixture. Before a tool whose annotations don't say `readOnlyHint: true`, Codex sends the
client `mcpServer/elicitation/request` (the feature `tool_call_mcp_elicitation`, on by default):

- `serverName`, `mode: "form"`, an empty `requestedSchema`, and in `_meta`:
  `codex_approval_kind: "mcp_tool_call"`, `tool_name`, `tool_params`, `tool_annotations`,
  `persist: ["session", "always"]`.
- `{"action": "accept", "content": {}}` runs the tool once; the next call asks again.
- `{"action": "decline"}` ends the item as `failed` with "user rejected MCP tool call": the model
  reads that the user refused, and nobody has seen a question.

It asked in `read-only` with `on-request` and with `untrusted`, and in `workspace-write` with
`on-request`. With `never` and `danger-full-access` it didn't ask. Tools that only read were never
asked about.

Flux accepts for its own server alone, and only the tools that read or ask the user with a card of
Flux (`ToolSpec::read_only`, `self_confirm`); the rest is declined (`translate/own_tools.rs`). The
stand-in `fake/fake-codex.py` asks the same way, so a tool that Codex would refuse fails in the tests.

### Generated images — generated.jsonl

Two turns completed in 28.1 and 30.6 seconds. Do not use a short discovery timeout
for generation. The initial result was empty. On completion, imageGeneration carried
a revised prompt, savedPath, generationId and base64 result. The first PNG was
1,254 × 1,254 (947,152 bytes). Its bytes matched the saved file. The second PNG was
1,031,350 bytes. Reading the persistent item returned inline data again. Explicit
deferImages=true required experimentalApi. Neither run yielded the schema's alternative
fileId, so fetching by reference remains unverified. Treat missing data as unavailable.

**Privacy:** the ephemeral thread had no rollout but wrote a PNG under
`~/.codex/generated_images/<thread-id>/`. The persistent thread's image survived
thread/delete. Both test outputs were removed separately. An ephemeral flag alone
cannot satisfy private automation requirements. Keep private support off until image
generation is disabled for private runs and storage, logging and error paths have been
validated. Never send private or user-supplied media to agent-images.

### Hidden sessions (0.178.0, 2026-12-17)

Hidden chats and private automation steps run an ephemeral thread (path=null) in an
app-server started with `-c sqlite_home=<private>/sqlite`, `CODEX_SQLITE_HOME`, `-c
log_dir=<private>/log`, `history.persistence="none"`, memories off and `--disable` for
memories, memory_tool, shell_snapshot and image_generation (`src/private.rs`). The
private directory (0700, under Flux's caches) is removed on close, kill or app-server
exit; the next start sweeps directories whose Flux pid is gone. auth.json stays in the
default CODEX_HOME.

A nested `features` object in the thread `config` replaces the whole features table: it
undid the process `--disable shell_snapshot` and a snapshot named after the thread
landed in `shell_snapshots/`. Dotted keys (`features.shell_snapshot=false`) keep the
other features.

Codex applies every thread `config` key as a dotted path that replaces the value there,
so Flux sends leaf paths only (`src/protocol.rs`): `mcp_servers.flux`,
`features.image_generation`, `sandbox_workspace_write.writable_roots`. A nested table
would wipe the user's `config.toml` table of the same name (their own MCP servers,
features such as memories, `network_access`). Checked live on 0.178.0: a thread started
with `features.shell_snapshot=false` wrote no shell snapshot while one with no config
did, and a server given as `mcp_servers.<name>` started (`mcpServer/startupStatus/updated`)
just as the nested form did.

Live checks with a unique marker, comparing every file under `~/.codex` by hash and
dumping its SQLite databases: a completed turn, a turn whose app-server and client were
SIGKILLed mid-answer, and an image request changed only `models_cache.json` (model
catalog). The marker and thread id were found nowhere under it. The crash left Codex's
own `tmp/arg0-macos/codex-arg0*` helper (symlinks to the binary), which the next Codex
start removes. With image generation off the model had no image tool.

### Beta 2 findings (0.178.0, 2026-12-17)

- **Reasoning.** With `summary: "detailed"` the tested model (gpt-6.2-sol, 4 short
  ephemeral turns) still sent reasoning items with an empty `summary`. Flux shows
  «Thinking…» when a top-level reasoning item starts (not while replaying history) and a
  summary only when one comes.
- **Plan.** Asked to call `update_plan`, the model answered that the tool is not available;
  no plan item arrived. The plan view stays for when it does.
- **Child processes.** On startup in a fresh `CODEX_HOME` the app-server runs
  `git fetch https://github.com/openai/plugins.git` (plugin sync). Those git processes
  outlive both stdin EOF and SIGKILL of the app-server. With the author's home no children
  appeared within 8 s of `initialize`; `codex-code-mode-host` exits on stdin EOF. Flux
  starts the app-server in its own process group and kills the group on close, kill, exit
  and Flux quit (`process.rs`, `end_all`).
- **fileId images.** Never seen live. When an `imageGeneration` item has neither base64
  bytes nor `savedPath`, Flux reads `<codexHome>/generated_images/<thread>/<item-id>.png`
  (`codexHome` from `initialize`; plain ids only).
- **Command writes in Ask mode.** `commandExecution` items carry `commandActions`. When a
  command waits for approval, Flux snapshots the git worktree into a scratch index and
  object directory (the repo's objects as alternates, nothing written to `.git`) and diffs
  it at `item/completed`, so files the approved command wrote join the turn's changes and
  undo (`src/worktree.rs`; 8 s, 200 files, 2 MB per file). Auto-approved commands in a
  writable sandbox are not snapshotted.
