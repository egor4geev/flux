# Codex app-server protocol for Flux

Observed on macOS with Codex CLI 0.178.0 on 2026-12-16. The captures use a disposable
`CODEX_HOME` without credentials and a separate empty project. They cover local behavior.
The installed CLI reported a ChatGPT login, but its normal home was unwritable to the probe.
No successful model response or account quota was captured.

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
  Never replay fixture commands against a user's project or persist real private conversations.

## Observed exchanges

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
and logs. Keep private automation disabled until storage, generated files and error paths
are checked under an authenticated profile.

`turn/start` accepted text and an image URL (data URI) and emitted a userMessage.
Use the returned turn.id as expectedTurnId for `turn/steer` and turnId for `turn/interrupt`.
Steering returned the same ID. Interrupt was acknowledged before turn/completed with
status=interrupted. Another run returned -32600 for an inactive turn. Reconcile with
terminal events before retrying. An ephemeral single turn is a candidate for one-shot requests.

The default handshake rejected thread/start.dynamicTools with -32600. With experimentalApi=true,
thread/start accepted a function spec, and turn/start accepted collaborationMode with mode=plan
and settings.model and settings.reasoning_effort. A settings update followed. The stream failed
at DNS lookup. An error notification with willRetry=true is nonterminal. A model-generated plan,
dynamic tool invocation and successful proxy routing remain unverified.

### MCP — mcp.jsonl

The probe configured mcp_servers.flux on the local server with the installed Flux 0.8.1
executable, args containing `--mcp-bridge` and a temporary FIFO endpoint, and a one-use
FLUX_MCP_TOKEN in the subprocess environment. A test host behind the real bridge answered
discovery, initialization, tools/list and tools/call. The explicit `mcpServer/tool/call`
request for flux/probe returned flux-ok with isError=false. This tests the relay independently
of model tool selection or a live plugin. Keep the bridge credential out of logs, fixtures
and command-line arguments. Prefer this transport until dynamic tool parity is established.

## Schema findings awaiting authenticated traces

- Map item/agentMessage/delta and item/reasoning/summaryTextDelta to separate streams.
  Track thread/tokenUsage/updated and account/rateLimits/updated independently.
  Check primary and secondary windowDurationMins before assigning labels.
- Respond to item/commandExecution/requestApproval and item/fileChange/requestApproval
  using their request IDs and decision values. Handle item/permissions/requestApproval
  as a scoped permission grant and item/tool/requestUserInput as answers keyed by question ID.
  Do not auto-grant on unknown input, timeout or disconnect.
- A fileChange has changes with path, kind and diff. Kinds include add, delete and update
  with optional move_path. Capture create, modify, rename and delete before implementing
  patch inversion. Validate old and new contents against snapshots in a disposable project.
  An unknown original must never be treated as a newly created file. Check turn/diff/updated
  separately from item-level changes.
- An imageGeneration item may contain result or fileId, plus optional savedPath,
  revisedPrompt, status and failure. Verify reference resolution, image bytes, failures,
  cleanup, timeouts and whether ephemeral mode writes images. Only generated output from
  eligible sessions may enter remote delivery.
- Collect a completed text turn, a visual answer, retry and cancellation behavior, approval
  and question round trips, plan updates, subagent activity, a real Flux tool invocation,
  authenticated quota windows and a successful one-shot answer before claiming live support.
