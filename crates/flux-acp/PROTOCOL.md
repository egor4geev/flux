# Antigravity CLI (`agy acp`) & Agent Client Protocol v1 (Flux host reference)

**Sources.** Recorded live against `agy` **1.5.20** (Antigravity ACP Server, Google AI Pro subscription, model `gemini-4-hydrogen-low` / `gemini-4-hydrogen-medium`) on 2026-11-30 on macOS arm64. Cross-checked against the ACP v1 specification and Antigravity CLI documentation (`agy acp --help`, `agy --help`).

**Tags.** **[V]** observed in a live recording (`01`–`08` below). **[D]** documented in CLI help or official docs, not exercised live. **[≠]** diverges from or extends standard ACP v1.

**Schema crate decision (Part 0).** Flux uses its own tolerant JSON-RPC / ACP parser over `serde_json::Value` in `flux-acp` (matching `flux-claude` and `flux-lsp`), **not** `agent-client-protocol` / `agent-client-protocol-schema`. Reasons:
1. `agy acp` mixes ACP v1 with draft/unstable methods (`session/list`, `session/resume`, `session/close`, `elicitation/create`, `usage_update`) and vendor extensions (`tool_call.name`, `tool_call.args`, `_meta.antigravity`, duplicate camelCase/snake_case keys in `initialize`).
2. `agent-client-protocol-schema` marks all structs/enums `#[non_exhaustive]`, splits draft APIs behind unstable features that shift across minor releases, and pulls in extra dependencies (`schemars`, proc-macros, etc.).
3. Tolerant `serde_json::Value` parsing keeps `flux-acp` dependency-free beyond `serde_json`, `futures`, and `flux-platform`, and guarantees unknown updates or fields never break a live session.

---------------------------------------------------------------------------------------------------

## 0. Rules for the host

1. **Spawn** `agy acp` (stdin/stdout JSON-RPC 2.0, one UTF-8 JSON object per line `\n`) **[V]**. Pass optional flags (`--sandbox`, `--dangerously-skip-permissions`, `--disable-telemetry`, `--add-dir`, extra args). Set `HTTPS_PROXY` / `HTTP_PROXY` / `ALL_PROXY` when the user configures a per-agent proxy **[V 07c]**.
2. **Handshake & lazy session creation.** Send `initialize` first **[V]**. **Do not** call `session/new` for an empty draft tab: `session/new` immediately creates and persists a conversation on disk (visible in `agy conversations list`) **[V 01]**. Call `session/new` only when the user sends the first message.
3. **Auth check without side effects.** `initialize` succeeds even when signed out **[V 07a]**. Calling `session/list` with `{}` right after `initialize` checks auth without creating a conversation: returns `-32000 "Authentication required"` when signed out **[V 08a]** and `{"sessions": [...]}` when signed in **[V 08b]**.
4. **JSON-RPC IDs.** Preserve the exact JSON `id` value (number or **string**) on agent→client requests: `agy acp` sends string IDs like `"id": "1"` for `session/request_permission` and `elicitation/create` **[V 02a, 03]**.
5. **Tolerant parsing.** Ignore unknown `sessionUpdate` types, extra fields, and non-JSON lines. `agy acp` emits both standard ACP fields and extra fields (`name`, `args`) on tool calls **[V 02a]**.
6. **Client capabilities (`fs`, `terminal`).** Even when the client advertises `fs.readTextFile`, `fs.writeTextFile`, and `terminal`, `agy acp` **never** invokes `fs/*` or `terminal/*` — it performs all file I/O and command execution internally **[V 02a, 02b]**. Always advertise `elicitation: { form: {} }` so `ask_question` reaches the client **[V 03, 05b]**.
7. **In-flight prompts & mid-turn steering.** Sending a second `session/prompt` while a turn is running immediately resolves the *first* `session/prompt` with `{"stopReason": "end_turn"}` (no `usage`) and streams the remainder of the run plus the steered response under the *second* `session/prompt` **[V 04b]**. Track active prompt IDs and mark the session idle only when the **last** in-flight `session/prompt` returns.
8. **Cancellation.** Send notification `session/cancel` (`{"sessionId": ...}`). Pending `session/request_permission` / `elicitation/create` calls are aborted server-side (do not send a reply after cancelling); the active tool transitions to `failed` and `session/prompt` resolves with `{"stopReason": "cancelled"}` **[V 04a]**.
9. **Diffs & artifacts.** Completed `edit_file` / `write_file` tool calls include full-file `{"type": "diff", "path", "oldText"?, "newText"}` blocks (and `session/load` replays them) **[V 02a]**. Exclude `write_file` calls with `rawInput.ArtifactMetadata` (written under `~/.gemini/antigravity-cli/brain/<id>/`) from workspace `changed_files` / rollback **[V 03]**.
10. **MCP tools.** Stdio MCP servers passed in `session/new.mcpServers` work natively **[V 06]**. `agy acp` names tools `mcp_<server>_<tool>` (single underscore) and sends `session/request_permission` even when `annotations.readOnlyHint == true` **[V 06]**. Flux auto-approves its own read-only `mcp_flux_*` tools in the permission handler.
11. **History filtering.** `session/list` ignores the `cwd` parameter and returns conversations from all workspaces **[V 01]**. Filter by `session.cwd` client-side. Delete conversations via `agy conversations clean --yes <id>` (also removes child subagent conversations) **[V 05a]**.
12. **Quotas.** Not available over ACP. Fetch via `agy -p /usage --output-format json` (runs with 0 turns and no saved conversation in ~3 s) **[V 07b]**. **Never** run it when unauthenticated — it hangs waiting for interactive login **[V 08a]**; always pass `stdin(null)` and enforce a timeout.

---------------------------------------------------------------------------------------------------

## 1. Spawning and CLI commands

### 1.1 `agy acp` flags [D]

```
agy acp [--stdio] [--sandbox] [--dangerously-skip-permissions]
        [--disable-telemetry] [--add-dir <dir>]... [--agent <name>]
        [--process-per-session] [--ide-mcp-port <port>] [--log-file <path>]
```

- `--stdio` is the default transport.
- `--login` runs interactive Google OAuth in a terminal and exits (used for Sign In in Flux's terminal).
- `--version` prints bare semver: `1.5.20` **[V]**.
- `agy --conversation <id>` (aliases `-r`, `--resume`) opens a saved session in the terminal CLI **[D]**.
- `agy conversations list` prints saved conversations; `agy conversations clean --yes <id>` deletes a conversation and its subagents **[V 01–08]**.
- `agy models` prints `<modelId>\t<Display Name>` lines to stdout **[V 08]**.

### 1.2 Environment & proxy [V 07c]

- `agy acp` respects `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY`. When pointed at an unreachable proxy (`http://127.0.0.1:1`), `session/new` succeeds locally without `models` or `_meta.antigravity.tier`, `session/set_config_option` returns `-32602 "Unknown model ID"`, and `session/prompt` emits an `agent_message_chunk` warning (`⚠ failed to construct executor: plan model not specified`) and ends the turn **[V 07c]**.
- Logs are written by `agy` under `~/.gemini/antigravity-cli/log/acp-*.log` **[D]**.

---------------------------------------------------------------------------------------------------

## 2. `initialize` [V 01]

**Request (client → agent):**

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "initialize",
  "params": {
    "protocolVersion": 1,
    "clientInfo": { "name": "flux", "version": "0.6.3" },
    "clientCapabilities": {
      "elicitation": { "form": {} }
    }
  }
}
```

**Response (agent → client):**

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "result": {
    "protocolVersion": 1,
    "agentInfo": { "name": "Antigravity ACP Server", "version": "1.5.20" },
    "agentCapabilities": {
      "loadSession": true,
      "load_session": true,
      "promptCapabilities": { "image": true, "audio": false, "embeddedContext": true },
      "sessionCapabilities": {
        "resume": {}, "close": {}, "load": {}, "list": {}, "additionalDirectories": {}
      },
      "session_capabilities": { "...": "same" },
      "auth": { "logout": {} },
      "_meta": {
        "antigravity": {
          "tier": true,
          "systemPrompt": { "append": true }
        }
      }
    },
    "authMethods": [
      { "id": "oauth-personal", "name": "Log in with Google", "description": "..." },
      { "id": "oauth-business", "name": "Log in with Gemini Enterprise", "description": "..." },
      { "id": "gemini-api-key", "name": "Gemini API key", "description": "..." },
      { "id": "agent-platform", "name": "Gemini Enterprise Agent Platform", "description": "..." }
    ]
  }
}
```

Notes:
- Succeeds even when signed out **[V 07a]**.
- `agentCapabilities` duplicates `loadSession`/`load_session` and `sessionCapabilities`/`session_capabilities` **[≠ V 01]**.

---------------------------------------------------------------------------------------------------

## 3. Sessions: `new`, `list`, `load`, `resume`, `close`

### 3.1 `session/new` [V 01, 06, 08b]

**Request:**

```json
{
  "jsonrpc": "2.0",
  "id": 2,
  "method": "session/new",
  "params": {
    "cwd": "/path/to/project",
    "mcpServers": [
      { "name": "flux", "command": "/path/to/flux", "args": ["--mcp-bridge", "..."], "env": [] }
    ],
    "additionalDirectories": ["/extra/dir"],
    "_meta": {
      "antigravity": {
        "systemPrompt": { "append": "Extra instructions." }
      }
    }
  }
}
```

- `mcpServers` is required (pass `[]` if none). Each stdio entry has `{ name, command, args, env }` (`env`: array of `{ name, value }`).
- `additionalDirectories` and `_meta.antigravity.systemPrompt.append` are optional and accepted **[V 08b]**.
- **Error when signed out:** `{"code": -32000, "message": "Authentication required"}` **[V 07a]**.

**Response:**

```json
{
  "sessionId": "3fe5d3c9-...",
  "models": {
    "currentModelId": "gemini-4-neon-high",
    "availableModels": [
      { "modelId": "gemini-4-neon-high", "name": "Gemini 4 Neon (High)" },
      { "modelId": "gemini-4-hydrogen-low", "name": "Gemini 4 Hydrogen (Low)" }
    ]
  },
  "modes": {
    "currentModeId": "default",
    "availableModes": [
      { "id": "default", "name": "Default", "description": "Ask before edits and commands, per your permission settings." },
      { "id": "accept-edits", "name": "Accept edits", "description": "Approve file edits in the workspace without asking." },
      { "id": "auto", "name": "Auto", "description": "Approve edits and safe commands; ask before irreversible actions." },
      { "id": "plan", "name": "Plan", "description": "Plan carefully before executing a task." }
    ]
  },
  "configOptions": [
    {
      "id": "model", "name": "Model", "category": "model", "type": "select",
      "currentValue": "gemini-4-neon",
      "options": [
        { "value": "gemini-4-neon", "name": "Gemini 4 Neon" },
        { "value": "gemini-4-hydrogen", "name": "Gemini 4 Hydrogen" }
      ]
    },
    {
      "id": "thought_level", "name": "Thinking Level", "category": "thought_level", "type": "select",
      "currentValue": "high",
      "options": [
        { "value": "low", "name": "Low" },
        { "value": "medium", "name": "Medium" },
        { "value": "high", "name": "High" },
        { "value": "xhigh", "name": "Extra" }
      ]
    },
    {
      "id": "mode", "name": "Mode", "category": "mode", "type": "select",
      "currentValue": "default",
      "options": [ "...same 4 modes..." ]
    }
  ],
  "_meta": {
    "antigravity": {
      "tier": { "name": "Google AI Pro", "id": "g1-pro-tier", "upgradeUri": "https://antigravity.google/g1-upgrade" }
    }
  }
}
```

Immediately after `session/new`, `agy` pushes `available_commands_update` (13 commands/skills) and `usage_update` (`used: 0, size: 1048576`) **[V 01]**.

### 3.2 `session/set_config_option`, `session/set_mode`, `session/set_model` [V 01, 03, 08b]

```json
{ "method": "session/set_config_option", "params": { "sessionId": "...", "configId": "model", "value": "gemini-4-hydrogen-low" } }
```

- `configId` values: `"model"`, `"thought_level"`, `"mode"`.
- Passing a combined model ID like `"gemini-4-hydrogen-low"` to `configId: "model"` sets **both** `model` (`"gemini-4-hydrogen"`) and `thought_level` (`"low"`) in one call **[V 01]**.
- Setting `configId: "thought_level"` independently changes only `thought_level` **[V 08b]**.
- Setting `configId: "mode"` returns updated `configOptions` and emits both `current_mode_update` and `config_option_update` **[V 03]**.
- Legacy `session/set_mode` (`{sessionId, modeId}`) and `session/set_model` (`{sessionId, modelId}`) also return `{}` **[V 08b]**. Prefer `session/set_config_option`.

### 3.3 `session/list` [V 01, 08a, 08b]

**Request:** `{"cwd": "/path/to/project"}` (or `{}`).
**Response:**

```json
{
  "sessions": [
    {
      "sessionId": "3fe5d3c9-...",
      "cwd": "/path/to/project",
      "title": "Hello From Hydrogen",
      "updatedAt": "2026-11-30T12:07:59Z"
    }
  ]
}
```

- **Caveat [≠ V 01]:** `agy acp` ignores `params.cwd` and returns sessions across all directories. Flux must filter by `cwd` (canonicalized) client-side.
- Works right after `initialize` without calling `session/new` **[V 08b]**; returns `-32000 "Authentication required"` when signed out **[V 08a]**.

### 3.4 `session/load`, `session/resume`, `session/close` [V 01, 02a]

- `session/close` (`{"sessionId"}`) → `{}` **[V 01]**.
- `session/load` (`{"sessionId", "cwd", "mcpServers": [...]}`):
  - **Before** returning its JSON-RPC result, replays the entire conversation as `session/update` notifications: `user_message_chunk`, `agent_message_chunk`, and completed/failed `tool_call` frames **including full `diff` content blocks** (`oldText` / `newText`) **[V 01, 02a]**.
  - **After** returning the result (same shape as `session/new` with restored `currentModelId` and `configOptions`), sends `available_commands_update`, `usage_update` (restored `used`), and `session_info_update` (restored `title`) **[V 01]**.
- `session/resume` (`{"sessionId", "cwd", "mcpServers": [...]}`):
  - Returns immediately with the same result shape as `session/new`, **without** replaying message/tool chunks (only `available_commands_update` and `session_info_update`) **[V 01]**.

---------------------------------------------------------------------------------------------------

## 4. `session/prompt` and `session/cancel`

### 4.1 Prompt content blocks [V 01, 05b]

```json
{
  "method": "session/prompt",
  "params": {
    "sessionId": "...",
    "prompt": [
      { "type": "text", "text": "Explain this image." },
      { "type": "image", "mimeType": "image/png", "data": "<base64>" }
    ]
  }
}
```

**Response:**

```json
{
  "stopReason": "end_turn",
  "usage": {
    "inputTokens": 15365,
    "outputTokens": 470,
    "cachedReadTokens": 17318,
    "cachedWriteTokens": 0,
    "thoughtTokens": 196,
    "totalTokens": 33153
  }
}
```

- `stopReason` observed values: `"end_turn"`, `"cancelled"` **[V 01, 04a]**; ACP also defines `"max_tokens"`, `"max_turn_requests"`, `"refusal"`.
- `usage` may be omitted (e.g., when a prompt is superseded by a concurrent prompt, or on executor error) **[V 04b, 07c]**.

### 4.2 Cancellation [V 04a]

Client sends notification: `{"method": "session/cancel", "params": {"sessionId": "..."}}`.
- Any pending `session/request_permission` is dropped by `agy` (no client reply required).
- Active tool receives `tool_call_update` (`status: "in_progress"` → `status: "failed"`, empty output).
- In-flight `session/prompt` resolves with `{"stopReason": "cancelled", "usage": {...}}`.

### 4.3 Mid-turn steering (concurrent `session/prompt`) [V 04b]

When prompt #2 arrives while prompt #1 is still running:
1. `agy` **immediately** replies to prompt #1 with `{"stopReason": "end_turn"}` (no `usage`).
2. Ongoing chunks from turn #1 continue streaming via `session/update`.
3. Once the current model generation finishes, `agy` processes prompt #2, streams its chunks, and resolves prompt #2 with `{"stopReason": "end_turn", "usage": {...}}`.

---------------------------------------------------------------------------------------------------

## 5. `session/update` notifications

Every notification has `params: { sessionId, update: { sessionUpdate: "<kind>", ... } }`.

| `sessionUpdate` | Payload | Notes |
|---|---|---|
| `agent_message_chunk` | `content: { type: "text", text }` | Streamed Markdown response **[V 01, 04b]** |
| `agent_thought_chunk` | `content: { type: "text", text }` | Streamed reasoning summary (emitted when thinking is non-empty, e.g. Medium+) **[V 03]** |
| `user_message_chunk` | `content: { type: "text", text }` | Replayed user messages during `session/load` **[V 01, 02a]** |
| `tool_call` | See §5.1 | Tool started (or replayed in `session/load`) **[V 02a]** |
| `tool_call_update` | See §5.1 | Tool status/output/diff update **[V 02a]** |
| `usage_update` | `used: u64, size: u64` | Context window usage (`size` = 1,048,576 for Gemini 4) **[V 01]** |
| `session_info_update` | `title?: string` | Auto-generated session title (arrives ~1 s after first prompt) **[V 01]** |
| `available_commands_update` | `availableCommands: [{ name, description, input? }]` | Slash commands and skills (13 built-in in `agy` 1.5.20) **[V 01]** |
| `config_option_update` | `configOptions: [...]` | Updated model / thought_level / mode selectors **[V 01, 03]** |
| `current_mode_update` | `currentModeId: string` | Emitted when mode changes **[V 03]** |
| `plan` | `entries: [{ content, priority, status }]` | Standard ACP task list **[D]** — not emitted by `agy` 1.5.20 (which uses `update_steps` tool calls instead, §5.3), but supported by `flux-acp` for other ACP agents |

### 5.1 `tool_call` and `tool_call_update` [V 02a, 03, 05a, 06]

```json
{
  "sessionUpdate": "tool_call_update",
  "toolCallId": "call_17564612400916555048",
  "name": "edit_file",
  "args": { "Path": "/.../hello.txt", "Target": "line 2", "Replacement": "line TWO" },
  "status": "completed",
  "kind": "edit",
  "title": "File hello.txt",
  "locations": [{ "path": "/.../hello.txt" }],
  "rawInput": { "Path": "/.../hello.txt", "Target": "line 2", "Replacement": "line TWO" },
  "rawOutput": {},
  "content": [
    {
      "type": "diff",
      "path": "/.../hello.txt",
      "oldText": "line 1\nline 2\nline 3\n",
      "newText": "line 1\nline TWO\nline 3\n"
    }
  ]
}
```

- **Statuses observed:** `in_progress` → `pending` (waiting for permission/elicitation) → `in_progress` → `completed` | `failed` **[V 02a, 03]**.
- **Kinds observed:** `"read"` (`read_file`), `"edit"` (`edit_file`, `write_file`), `"execute"` (`run_command`), `"other"` (`update_steps`, `ask_question`, `invoke_subagent`, `mcp_*`); standard ACP also defines `"delete"`, `"move"`, `"search"`, `"think"`, `"fetch"`, `"switch_mode"`.
- **Content item types:**
  - `{"type": "content", "content": {"type": "text", "text": "..."}}` — tool output (`read_file`, `run_command`, MCP tools) **[V 02a, 06]**.
  - `{"type": "diff", "path": "...", "oldText"?: "...", "newText": "..."}` — file diff **[V 02a]**:
    - On `session/request_permission` for `edit_file`: `oldText` / `newText` are the **replacement snippet** (`Target` / `Replacement`), NOT the full file **[V 02a]**.
    - On `tool_call_update` (`status: "completed"`) and `session/load` replay: `oldText` / `newText` are the **entire file before and after** (`oldText` omitted when `write_file` creates a new file) **[V 02a]**.
- **`run_command` output:** `rawOutput` is `{"output": "...", "exit_code": 0}` on completion, or a plain error string on permission denial **[V 02a]**.

### 5.2 Artifacts vs workspace edits [V 03]

In `plan` mode (or when writing artifacts), `agy` calls `write_file` with `rawInput.ArtifactMetadata` (`{ Summary, UserFacing, RequestFeedback }`) targeting `~/.gemini/antigravity-cli/brain/<sessionId>/implementation_plan.md` without asking permission.
- `flux-acp` must **not** treat calls carrying `rawInput.ArtifactMetadata` (or paths inside the agent's brain directory) as workspace edits for Git/changelist or file rollback.
- Plan mode in `agy` has **no** blocking plan-approval RPC (unlike Claude's `ExitPlanMode`): the agent writes the plan artifact and asks for approval in normal assistant text.

### 5.3 Tasks (`update_steps`) and Subagents (`invoke_subagent`) [V 03, 05a]

- **Tasks:** `agy` calls `name: "update_steps"`, `rawInput: { "steps": [{ "title": "...", "status": "pending" | "in_progress" | "done" | "skipped" | "failed" }] }`. Map `"done"` → `TaskStatus::Completed`, `"in_progress"` → `TaskStatus::InProgress`, others → `TaskStatus::Pending` (also handle standard ACP `sessionUpdate: "plan"`).
- **Subagents:** `agy` calls `name: "invoke_subagent"`, `rawInput: { "TypeName": "research", "Role": "...", "Prompt": "..." }`. The tool completes immediately when launched; **no child events** stream over ACP. The subagent runs inside `agy` and the main agent resumes in the same `session/prompt` turn when the subagent reports back **[V 05a]**.

---------------------------------------------------------------------------------------------------

## 6. Agent → Client requests

### 6.1 `session/request_permission` [V 02a, 06]

**Request (note string `"id"`):**

```json
{
  "jsonrpc": "2.0",
  "id": "1",
  "method": "session/request_permission",
  "params": {
    "sessionId": "...",
    "toolCall": {
      "sessionUpdate": "tool_call",
      "toolCallId": "call_...",
      "name": "edit_file",
      "args": { "Path": "...", "Target": "line 2", "Replacement": "line TWO" },
      "status": "pending",
      "kind": "edit",
      "title": "File hello.txt",
      "locations": [{ "path": "..." }],
      "rawInput": { "...": "..." },
      "content": [{ "type": "diff", "path": "...", "oldText": "line 2", "newText": "line TWO" }]
    },
    "options": [
      { "optionId": "allow", "name": "Allow", "kind": "allow_once" },
      { "optionId": "deny", "name": "Deny", "kind": "reject_once" }
    ]
  }
}
```

**Response:**

```json
{ "jsonrpc": "2.0", "id": "1", "result": { "outcome": { "outcome": "selected", "optionId": "allow" } } }
```

(Or `{"outcome": {"outcome": "cancelled"}}` if cancelled client-side.)

- `agy` 1.5.20 sends two options (`allow_once` / `reject_once`); ACP also defines `allow_always` / `reject_always` (handle all 4 kinds generically).
- ACP has **no** mechanism to send back user-edited diff content with an approval (`Capabilities::edit_diff_before_accept = false`).
- On `"deny"`, `agy` fails the tool call (`"user denied permission..."`) and ends the turn (`stopReason: "end_turn"`) **[V 02a]**.

### 6.2 `elicitation/create` (`ask_question`) [V 03, 05b]

Emitted when the agent invokes `ask_question` (requires `clientCapabilities.elicitation.form` in `initialize`).

**Single-select request:**

```json
{
  "jsonrpc": "2.0",
  "id": "1",
  "method": "elicitation/create",
  "params": {
    "sessionId": "...",
    "toolCallId": "call_...",
    "mode": "form",
    "message": "The agent has a question.",
    "requestedSchema": {
      "type": "object",
      "properties": {
        "q1": {
          "type": "string",
          "title": "Which color?",
          "oneOf": [
            { "const": "1", "title": "Red" },
            { "const": "2", "title": "Blue" }
          ]
        },
        "q1_other": {
          "type": "string",
          "title": "Other",
          "description": "Optional free-form answer to: Which color?"
        }
      }
    }
  }
}
```

**Multi-select property (`is_multi_select: true`) [V 05b]:**

```json
"q1": {
  "type": "array",
  "title": "Pick toppings",
  "items": {
    "anyOf": [
      { "const": "1", "title": "Cheese" },
      { "const": "2", "title": "Olives" }
    ]
  }
}
```

**Response:**
- Accept single-select: `{"action": "accept", "content": {"q1": "1"}}` (or `{"q1_other": "custom text"}` for free-form).
- Accept multi-select: `{"action": "accept", "content": {"q1": ["1", "2"]}}` (optionally with `"q1_other"`).
- Decline / cancel: `{"action": "decline"}` or `{"action": "cancel"}`.

---------------------------------------------------------------------------------------------------

## 7. Flux MCP Server over ACP [V 06]

Passing Flux's bridge as a stdio entry in `session/new.mcpServers` (`{"name": "flux", "command": ..., "args": ..., "env": []}`):
1. `agy` spawns the process and sends:
   - `server/discover` (optional extension; returning `-32601 Method not found` cleanly falls back to standard MCP) **[V 06]**.
   - `initialize` (`protocolVersion: "2025-11-25"`), `notifications/initialized`, `tools/list`, `notifications/roots/list_changed`.
   - `tools/call` with `params: { name, arguments, _meta: { "antigravity.google/conversation_id": ..., "antigravity.google/artifacts_dir": ..., "progressToken": ... } }`.
2. In `session/update` and `session/request_permission`, `agy` exposes tools under **`mcp_<server>_<tool>`** (single underscores: `mcp_flux_get_diagnostics`) and injects `toolSummary` into `rawInput` (stripped before `tools/call`).
3. `agy` sends `session/request_permission` even for `readOnlyHint: true` tools **[V 06]**. Flux's ACP connection checks the tool spec: read-only `mcp_flux_*` tools are auto-approved immediately; write plugin tools surface a confirmation card to the user.

---------------------------------------------------------------------------------------------------

## 8. Quotas (`agy -p /usage --output-format json`) [V 07b]

Run only when signed in, with `stdin(null)` and a timeout (e.g., 15 s):

```json
{
  "conversation_id": "",
  "status": "SUCCESS",
  "duration_seconds": 0,
  "num_turns": 0,
  "usage": { "input_tokens": 0, "output_tokens": 0, "total_tokens": 0 },
  "command": {
    "name": "usage",
    "data": {
      "groups": [
        {
          "name": "Gemini Models",
          "description": "Models within this group: Gemini 4 Neon, ...",
          "buckets": [
            {
              "id": "gemini-weekly",
              "name": "Weekly Limit Remaining",
              "window": "weekly",
              "remaining_fraction": 0.9219,
              "reset_time": "2026-12-07T10:10:37Z"
            },
            {
              "id": "gemini-5h",
              "name": "Five Hour Limit Remaining",
              "window": "5h",
              "remaining_fraction": 0.6957,
              "reset_time": "2026-11-30T15:10:37Z"
            }
          ]
        },
        {
          "name": "Claude and GPT models",
          "buckets": [
            { "id": "3p-weekly", "window": "weekly", "remaining_fraction": 1, "reset_time": "1970-01-01T00:00:00Z" },
            { "id": "3p-5h", "window": "5h", "remaining_fraction": 1, "reset_time": "1970-01-01T00:00:00Z" }
          ]
        }
      ]
    }
  }
}
```

- Note: `remaining_fraction` is **remaining** (0.0–1.0), whereas `flux_agent::LimitWindow::utilization` is **used** (`1.0 - remaining_fraction`).
- `reset_time == "1970-01-01T00:00:00Z"` indicates an unused bucket (no active window yet).

---------------------------------------------------------------------------------------------------

## 9. Summary of Gemini (`agy acp`) Capabilities Matrix

| Capability | Claude (`flux-claude`) | Gemini (`agy acp`) | Notes |
|---|---|---|---|
| Streaming text & thinking | Yes | Yes (`agent_message_chunk`, `agent_thought_chunk`) | Thinking emitted on Medium+ |
| Tool calls & diffs | Yes | Yes (full-file diffs on completion & `session/load`) | Exclude `ArtifactMetadata` |
| Edit diff before accepting | Yes (`updatedInput`) | **No** | ACP permission reply is `optionId` only |
| Interactive questions | Yes (`AskUserQuestion`) | Yes (`elicitation/create` form: single & multi-select + Other) | Needs `elicitation.form` cap |
| Plan mode & approval card | Yes (`ExitPlanMode` card) | Mode only (writes plan artifact, asks in text) | `plan_approval = false` |
| Task list | Yes (`TaskCreate`/`TodoWrite`) | Yes (`update_steps` tool + standard ACP `plan`) | |
| Live subagent tree | Yes (`parent_tool_use_id`) | **No** | `invoke_subagent` runs opaquely inside `agy` |
| File rollback & turn diff | Yes (`originalFile`) | Yes (from ACP `diff` `oldText`/`newText`) | Works across `session/load` |
| Edit message & resend | Yes (`--resume-session-at`) | **No** | No branch/rewind in ACP |
| `!` shell context without turn | Yes (quiet user frame) | **No** (attached to next prompt) | No context-only frame in ACP |
| Post-edit LSP hook | Yes (`PostToolUse` hook) | **No** (calls `mcp_flux_get_diagnostics` on demand) | |
| Flux & plugin MCP tools | Yes (in-process SDK MCP) | Yes (stdio bridge in `session/new.mcpServers`) | Auto-approve read-only `mcp_flux_*` |
| Images | Yes | Yes (`prompt` `image` block) | |
| History list / load / resume / delete | Yes (`~/.claude/projects`) | Yes (`session/list`, `session/load`, `session/resume`, `agy conversations clean`) | Filter `session/list` by `cwd` |
| Rate limits (5h / weekly) | Yes (`rate_limit_event` / `get_usage`) | Yes (`agy -p /usage --output-format json`) | Only when signed in |
| Context window usage | Yes | Yes (`usage_update`, 1M window) | |
| Per-agent proxy & country check | Yes | Yes (`HTTPS_PROXY` / `ALL_PROXY`) | |
| Open in terminal | `claude --resume <id>` | `agy --conversation <id>` | |
