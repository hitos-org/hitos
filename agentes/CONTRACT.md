# Hitos agent contract v0.1

*English · [Español](CONTRATO.md) · [Deutsch](VERTRAG.md)*

This contract lets any agent (a model through an API, an agent framework such as Claude Code, Hermes or OpenClaw, or your own agent) work on a Hitos plan. The agent **reads and proposes**; it never writes to the plan. A person accepts or rejects each proposal, and the engine recalculates it before anyone sees it. If this translation and [CONTRATO.md](CONTRATO.md) differ, the Spanish text prevails.

## Flow

1. A trigger with `agent.run`, or a direct request (`hitos ask`, or "Ask" in the viewer's AI panel), creates a **task** (`hitos.agent.task`) and delivers it to the agent through the configured adapter. In a direct request, `instruction` is what the person wrote and `event.type` is `hitos.user.request`.
2. The agent looks at the plan: with the Hitos MCP server, if it supports it, or with the `context` that comes with the task.
3. The agent returns a **result** (`hitos.agent.result`): in its reply, through the MCP tool `submit_result` or through the task's `callback`.
4. The runtime validates the result and applies each proposal to a **copy** of the plan. It then recalculates it and computes its events. The proposal waits for review with that impact, the one the engine calculated, not the one the agent claims.
5. A person accepts or rejects it: in the viewer's AI panel or with `hitos proposals accept|reject`.

## Task: what the agent receives

Schema: [`schema/agent-task.schema.json`](../schema/agent-task.schema.json).

| Field | Content |
| --- | --- |
| `kind`, `version` | `hitos.agent.task`, `0.1` |
| `taskId` | `<idempotency key of the run>-<action index>`; it is also the idempotency key |
| `role` | `planner` (resolve the event) or `reviewer` (review the whole plan); comes from `input.role` of `agent.run`, `planner` if missing |
| `instruction` | What is asked, with the event data already filled in |
| `language` | Language of the people who review (`en`, `es`, `de`): the agent writes `summary`, `rationale`, `reason` and `questions` in that language |
| `event` | The event that triggered it, in CloudEvents format |
| `project` | `id`, `name`, `statusDate` |
| `context` | Summary for agents without MCP: finish, baseline, critical path and affected items with dates, slack and driver (40 at most). With `role: reviewer`, also `review`: the engine's deterministic review (the one of `hitos review`, with `input.review` as options), with 60 findings at most, the most severe first, and `omitted` if there are more; and `items` starts with the items the findings name |
| `access.mcp` | How to open the Hitos MCP server limited to this task: `transport` (`stdio` or `http`), `command` and `args` (`hitos mcp <plan> --task <taskId>`), `url` if the connector declares `mcpUrl`, and the task's `token` |
| `access.callback` | Reserved; in v0.1 the asynchronous path is `submit_result` over MCP |
| `allowed` | Always `["propose"]` in v0.1 |
| `report` | Only with `role: reviewer`: `{"weekly": true}` if the weekly summary is also requested (`input.weekly`) |
| `limits` | `deadline`, `maxProposals` (`input.maxProposals`, or 3) and `maxChangesPerProposal` (10). The deadline is now + `timeoutSeconds` for local agents and one day for `agent-http` and `openclaw`, unless the connector sets `deadlineSeconds` |

The runtime stores each task in `.hitos-runtime/<project>/tasks/<taskId>.json`.

## Result: what the agent returns

Schema: [`schema/agent-result.schema.json`](../schema/agent-result.schema.json).

```json
{
  "kind": "hitos.agent.result",
  "version": "0.1",
  "taskId": "cc9a6e2544a2d4bd9ca7fb833a281fec-0",
  "status": "proposal",
  "summary": "5 of the 8 days are recovered by overlapping curing with stripping and using the alternative concrete mixer.",
  "proposals": [
    {
      "id": "P1",
      "title": "Alternative concrete mixer",
      "rationale": "Supplier B delivers on 30-10; the SNET constraint of 4-11 no longer applies.",
      "changes": [
        { "op": "replace", "path": "/items/T19/constraint", "value": { "type": "SNET", "date": "2013-10-30" },
          "reason": "New delivery date confirmed by purchasing" }
      ],
      "claimed": { "finishDeltaDays": -3 }
    }
  ],
  "questions": [],
  "agent": { "name": "hermes", "model": "…" }
}
```

`status` has four values: `proposal`, `no_change` (nothing to propose), `needs_info` (with `questions`) and `failed` (with `error`).

### Report (`report`)

Optional for any agent and expected from a reviewer (`role: reviewer`, instructions in [REVIEWER.md](REVIEWER.md), [REVISOR.md](REVISOR.md) and [PRUEFER.md](PRUEFER.md), which the runtime appends to the general ones):

```json
"report": {
  "summary": "Two payment milestones are at risk because of the slab.",
  "findings": [
    { "code": "HIT-V012", "severity": "warning", "item": "T19", "text": "The slab drives both payment milestones." },
    { "code": "AI-MISSING", "severity": "info", "text": "The occupancy permit is missing." }
  ],
  "weekly": { "headline": "A week with 3 days of delay", "moved": ["Finish: 12-11 → 15-11"], "decisions": ["Accept proposal 4"], "perPerson": { "R2": ["T19", "T20"] } }
}
```

| Field | Rule |
| --- | --- |
| `summary` | Text, 600 characters |
| `findings` | 30 at most: `severity` (`error`, `warning`, `info`) and `text` (600) required; `code` optional, `HIT-…` (from the engine) or `AI-…` (from the agent); `item` optional (64) |
| `weekly` | Optional: `headline` (300), `moved` and `decisions` (lists of 30 texts of 300), `perPerson` (30 resources, each with a list of 10 texts) |

The report is **untrusted data**: text only. A field not in the table, or a value that is not text, rejects the whole result, like a change outside the contract. The runtime removes control characters (terminal escape sequences) and bidirectional direction marks, cuts what goes over the limits and marks the report with `truncated: true`. Whoever shows it as HTML must escape it.

### Allowed changes

Paths point by ID, never by position: `/items/<id>/<field>`, `/links/<from>/<to>` and `/assignments/<task>/<resource>`.

| Path | Operations | Fields |
| --- | --- | --- |
| `/items/<id>/<field>` | `replace` | Scheduling: `duration`, `remainingDuration`, `constraint`, `calendar` |
| `/items/<id>/<field>` | `replace` | Text and structure: `name`, `notes`, `parent` (the summary it belongs to), `deadline` |
| `/items/<id>/<field>` | `replace` | Actual progress (a **tracking** proposal): `percentComplete`, `actualStart`, `actualFinish` |
| `/items/<id>/<field>` | `remove` | `constraint`, `notes`, `deadline`, `actualStart`, `actualFinish` |
| `/items/-` | `add` | A new item with an `id` that does not exist: `name`, `type` (`task`, `milestone` or `summary`), `duration` (required for a task), `parent`, `notes`. It may go inside a new summary of the same proposal |
| `/links/<from>/<to>` | `add`, `remove`, `replace` | `type`, `lag`, `strength`; also between new items of the same proposal |
| `/assignments/<task>/<resource>` | `add`, `remove`, `replace` | `units` (work, e.g. `"50%"`), `quantity` (material), `amount` (cost). The task may be a summary (§7.9) |

The agent can never change baselines, triggers, calendars, resources (creating them or changing their rates), fixed costs or the project. A proposal that touches actual progress (or `remainingDuration`) is marked `tracking: true` in the inbox: the viewer flags it as **progress**, so that someone who knows how the work is going confirms it.

There are two levels of rejection:
- **Contract:** a malformed result, or one with a change outside this table, is rejected as a whole. With `agent-cli` or `agent-http`, the `agent.run` action fails with the reason and is retried like any action; over MCP, `submit_result` returns the error.
- **Engine:** if the change meets the contract but leaves the plan invalid (an ID that does not exist, a cycle, an assignment that already exists), the proposal enters the inbox as `invalid`, with the reason.

## Hitos MCP server

```
hitos mcp plan.hitos [--task <taskId>] [--state folder]                    # stdio, one JSON-RPC message per line
hitos mcp plan.hitos --http 127.0.0.1:PORT [--task <taskId>] [--token T]   # Streamable HTTP: POST /mcp
```

- **Protocol:** JSON-RPC 2.0 with `initialize`, `notifications/initialized`, `ping`, `tools/list` and `tools/call`. `initialize` answers with the `protocolVersion` the client asks for if it is `2025-06-18`, `2025-03-26` or `2024-11-05`, and otherwise with `2025-06-18`. Each tool returns the JSON in `structuredContent` and also as text.
- **stdio:** what Claude Code, Claude Desktop or Hermes use on the same machine. Example configuration for an MCP client: `{"command": "hitos", "args": ["mcp", "C:/sites/plan.hitos"]}`. Without `--task` it serves the whole plan, and `submit_result` accepts any task that has not expired.
- **HTTP:** answers JSON (no SSE stream) and requires `Authorization: Bearer <token>`. The `--token` token works; if neither `--token` nor `--task` is given, the server generates one and shows it at start. An open task's `access.mcp.token` also works, and then the session is limited to that task. It rejects browser requests with a non-local `Origin`.
- **`--task`:** `get_task` returns that task, and `submit_result` only accepts its `taskId` and stops accepting results after `limits.deadline`.
- The server reads the plan from disk on every call, so it always answers about the current state.

| Tool | Arguments | Effect |
| --- | --- | --- |
| `plan_summary` | | Project, finish, baseline and variance, critical path, alerts (deadlines at risk, negative slack, engine warnings) and cost |
| `get_item` | `id` | Data, calculated dates, slack, driver, predecessors and successors |
| `explain` | `id` | Why an item has its date, with the driver as text |
| `impact` | `id`, `delay` (`5d`, `2w`, `4h` or `P5D`) | New finish, delta in days and items that change if the task takes longer |
| `simulate` | `changes` (grammar of this page; `reason` optional) | Applies the changes to a copy and returns the new finish, the delta and the main events, without saving anything |
| `review` | `options` (optional: `only`, `min`, `ignore`, thresholds such as `maxDurationDays`) | The plan's deterministic review, the one of `hitos review`: `HIT-…` findings with `code`, `severity`, `category`, `item`, `message`, `hint` and `data`, and a summary. Texts are in the runtime's language |
| `query` | `sql` | A read-only SQL query (SQLite dialect) over the tables of `hitos query`: `items`, `computed`, `links`, `resources`, `assignments`, `critical_path`, `drivers`, `upstream`, `downstream`. Up to 500 rows |
| `resource_usage` | `from`, `to` (`YYYY-MM-DD`), `step` (`day`, `week`, `month`, `all`), `exclude` | Load of each work resource by period in % of one person full time (§7.9): average, peak, capacity, overallocation and each task's share. With `exclude`, how busy someone is outside those tasks |
| `history_diff` | `n` (optional) | Differences between the version after change `n` of the history (by default, the previous one) and the current plan: finish, items with changed dates, added and removed |
| `baseline_compare` | | Items whose dates differ from the active baseline, the latest first |
| `level_preview` | | What resource leveling (§7.13) would delay and its effect on the finish, without saving anything |
| `compare_scenarios` | `scenarios` (`[{name, changes}]`, up to 6) | Each set of changes applied to its own copy: finish, delta and events for each, without saving anything |
| `list_events` | `limit` (20) | Latest events recorded by the runtime (`events.jsonl`) |
| `get_task` | | The `--task` task, or the plan's open tasks |
| `submit_result` | `result` | Validates the result and leaves its proposals in the inbox; it is the only tool that writes, and never to the plan |

## Proposal inbox

Each proposal lives in `.hitos-runtime/<project>/proposals/<NNNN>.json`, with a sequential number, and the received result is stored as is in `results/<taskId>.json`. The proposal stores:
- the agent's result (`summary`, `questions` and `agent`) and its changes with `reason`;
- each change converted into a transaction operation (`ops`);
- what the agent estimates (`claimed`);
- the impact the engine calculated (`impact`): `finishBefore`, `finishAfter`, `deltaDays`, the variance against the baseline, the main events and the fingerprint of the plan it was calculated on.

Receiving the same result twice does not duplicate proposals. The states are `pending`, `accepted`, `rejected` and `invalid`; `tracking: true` marks those that change actual progress.

If the result brings `report`, the runtime stores the sanitized version in `reports/<taskId>.json`, with the `summary`, the `agent` and the numbers of the proposals it left, and the copy in `result.report` of each proposal. A `no_change` result with a report leaves the report even if there are no proposals.

```
hitos ask plan.hitos "Who is free for T12?" [--agent alias] [--role reviewer]
hitos proposals list plan.hitos [--json]
hitos proposals show plan.hitos 3 [--json]
hitos proposals accept plan.hitos 3 [--by name] [--dry-run]
hitos proposals reject plan.hitos 3 [--by name] [--reason text]
```

- **Viewer AI panel** (`hitos serve`): ask a configured agent, with quick requests (who is free, missing links, a draft plan from a text, meeting notes to progress, why dates moved, earned value, risks, cleaning up an import, translating, comparing options), and accept or reject each proposal seeing its effect on the finish.
- **Accepting** applies `ops` as one transaction: it validates, recalculates, saves and records it in the history, so `hitos undo` reverts it. If the plan changed since the proposal was calculated, it recalculates the impact on the current plan and shows it with a warning before applying it. If it is no longer applicable, it marks it `invalid`.
- **Reports:** `hitos proposals show` shows the proposal's report and `hitos proposals report plan.hitos [taskId|latest] [--json]` shows a stored report.
- **`plan.propose`** does not leave the machine. It stays as a record that links the proposals left by the `agent.run` of the same run, or says that the agent will answer later.

## Adapters

Each alias in `connectors.json` (in `.hitos-runtime/<project>/`) chooses an adapter. They all deliver the same task and expect the same result. No adapter uses a shell: the program receives its arguments as they are.

Language: the instructions (`INSTRUCTIONS.md`, `INSTRUCCIONES.md` or `ANWEISUNGEN.md`) and the task texts are in the agent alias's `lang`, if it has one; otherwise in `agentLang` or `lang` at the root of `connectors.json`; otherwise in English. The root `lang` also sets the language of messages for people (if missing, `HITOS_LANG`; otherwise English).

| Type | Configuration | How the agent is launched | How the result comes back |
| --- | --- | --- | --- |
| `agent-cli` | `command`, `args`, `timeoutSeconds` (600) | Runs `command args…` with the task as JSON (UTF-8) on standard input | Standard output |
| `agent-http` | `url`, `tokenEnv`, `timeoutSeconds`, `mcpUrl` | `POST` of the task to `url`, with `Idempotency-Key: <taskId>` and `Authorization: Bearer` if there is `tokenEnv` | `200` with the result; another `2xx` (e.g. `202`) is asynchronous, through `submit_result` |
| `claude` | `command` (`claude`), `model`, `args`, `mcp`, `timeoutSeconds` | `claude -p --output-format json [--model M] [args…]`, with the instructions and the task on standard input. With `"mcp": true` it adds `--mcp-config` (the Hitos MCP server for that task) and `--allowedTools mcp__hitos` | The `result` field of the output, or `submit_result` |
| `hermes` | `command` (`hermes`), `args`, `timeoutSeconds` | `hermes chat [args…] -q <message>`. The message carries the instructions and the compact task, with 12 context items (4 if `hermes` is a `.cmd`, which allows 8 KB on a single line) | Standard output, or `submit_result` |
| `openclaw` | `url` (the gateway, e.g. `http://127.0.0.1:18789`), `agentId`, `tokenEnv`, `timeoutSeconds` | `POST <url>/hooks/agent` with `{message, name: "Hitos", agentId}`, `Authorization: Bearer` and `Idempotency-Key` | Asynchronous: `submit_result` over MCP |
| `llm` | `api` (`openai`, `anthropic` or `ollama`), `url`, `model`, `tokenEnv`, `options`, `timeoutSeconds` | One request to the model, with no agent framework: the instructions as the system message and the task as the user message. With `openai`, `POST <url>/chat/completions` (any compatible API: Ollama `http://127.0.0.1:11434/v1`, LM Studio `http://127.0.0.1:1234/v1`, vLLM, llama.cpp, OpenAI, Mistral, DeepSeek, Groq, OpenRouter, Gemini). With `anthropic`, `POST <url>/v1/messages` (by default `https://api.anthropic.com`). With `ollama`, `POST <url>/api/chat` (by default `http://127.0.0.1:11434`): it asks for the context the task needs (`options.num_ctx`) and forces the shape of `hitos.agent.result` with `format`. `options` is copied as is into the request (`temperature`, `max_tokens`…); with `ollama`, its `options` is merged with the calculated `num_ctx` | The text of the reply |
| `a2a` | `url`, `tokenEnv`, `timeoutSeconds` | A2A protocol: `POST <url>` JSON-RPC `message/send` with a text message (the instructions and the task), `Authorization: Bearer` and `Idempotency-Key` | The text parts of the message or of the A2A task's artifacts; if the task is still `submitted` or `working`, asynchronous through `submit_result` |

The message of `claude`, `hermes`, `openclaw` and `a2a` is the text of [INSTRUCTIONS.md](INSTRUCTIONS.md) followed by the task as JSON; the system message of `llm` is that same text. If the task is a review (`role: reviewer`), [REVIEWER.md](REVIEWER.md) (or its version in the agent's language) is appended. `hermes` also cuts `context.review.findings` to the same number as the context items.

Example:

```json
{
  "local-model": { "type": "llm", "api": "ollama", "model": "qwen3:8b", "options": { "options": { "temperature": 0 } } },
  "planner-agent": { "type": "agent-cli", "command": "python", "args": ["C:/agents/planner.py"], "timeoutSeconds": 120 },
  "claude-agent": { "type": "claude", "model": "sonnet", "mcp": true, "timeoutSeconds": 600 },
  "hermes-agent": { "type": "hermes", "timeoutSeconds": 600 },
  "remote-agent": { "type": "agent-http", "url": "https://agents.example.com/hitos", "tokenEnv": "HITOS_AGENT_TOKEN", "mcpUrl": "http://10.0.0.5:8780/mcp" },
  "openclaw-agent": { "type": "openclaw", "url": "http://127.0.0.1:18789", "agentId": "planner", "tokenEnv": "OPENCLAW_HOOKS_TOKEN" },
  "a2a-agent": { "type": "a2a", "url": "https://agents.example.com/a2a", "tokenEnv": "A2A_TOKEN" }
}
```

- **Reading the result:** the runtime looks in the reply for the first JSON object with `"kind": "hitos.agent.result"`, even if it comes among text or inside another JSON (like the `result` field of `claude -p --output-format json`). The channel already identifies the task, so a miscopied `taskId` is corrected.
- **Idempotency:** if a task's result has already arrived (for example, through `submit_result` during the call), a retry does not call the agent again.
- **Failures:** the action fails if the program ends with a non-zero code and no result, on an HTTP error reply, on a timeout, or if the result does not meet the contract. It is retried with exponential backoff and goes to `dead_letter` on the third failure.
- **Windows:** a `command` without an extension is looked up in the PATH as `.exe`, `.cmd` or `.bat`. Tools installed with npm, such as `claude`, are `.cmd`.

## Reviewer and weekly summary

An `agent.run` with `input.role: "reviewer"` asks for a review of the whole plan. The trigger recipes prepare it:

```
hitos trigger add plan.hitos --recipe review-plan --agent local-model [--notify mail] [--days 2]
hitos trigger add plan.hitos --recipe weekly-summary --agent local-model --notify mail
```

- Each recipe creates four triggers, one per event: `hitos.project.finish_changed` (with `--days N`, only if it moves N days or more), `hitos.project.status_date_changed` (every update of the status date: the weekly review), `hitos.item.deadline_at_risk` and `hitos.item.start_overdue`. All four must be activated.
- `agent.run` is high risk: the triggers ask for approval (`approval.required: true`).
- **One review per batch:** the runtime groups the activations of the same batch of events whose actions are the same and contain a reviewer `agent.run`; it creates a single run and the rest stays in the log as grouped.
- **Sending the report:** an `email.send`, `webhook.call` or `event.publish` action with `"include": "report"` carries the report of the previous `agent.run` of the same run in `input.report`; in an email, the report as text is also added to `body`. If the agent returned no report, its `summary` goes. If the agent is asynchronous (`agent-http` with `202`, `openclaw`) and its result has not arrived yet, the action waits without spending attempts: it looks again every 5 minutes until the task's deadline, and then fails like any action. The `{{…}}` templates do not work for this: they are filled in when the trigger fires, before the agent answers.
- `weekly-summary` (`resumen-semanal`) also asks for `report.weekly` (`input.weekly: true`).
- v0.1 limitation: there is no event of its own for a change of the status date. A weekly update in which nothing is late or moves produces no events and does not launch the review.

## `command` connector (`command.run`)

Runs a local program. The plan only names the alias; the program and its arguments are in each installation's `connectors.json`.

```json
{ "notify-erp": { "type": "command", "program": "C:/erp/notify.exe", "args": ["--event", "{0}", "--task", "{1}"], "timeoutSeconds": 60, "cwd": "C:/erp" } }
```

- `{0}`, `{1}`… are replaced by the elements of the trigger's `input.args`, already rendered (e.g. `["{{event.type}}", "{{item.id}}"]`). Each stays a single argument even if it contains spaces or `&`. A placeholder without a value makes validation fail.
- The program receives `HITOS_IDEMPOTENCY_KEY`, `HITOS_EVENT_TYPE` and `HITOS_PROJECT` as environment variables.
- The action's result stores `exitCode` and `stdout`, cut to 4 KB. A non-zero code is a failure with retry, and a program that goes over `timeoutSeconds` is stopped.
- It is high risk: it always asks for approval.

## `smtp` connector (`email.send`)

Sends email with the user's own mail server: `{"type": "smtp", "host", "port", "tls": "implicit" | "starttls" | "none", "user", "passwordEnv", "from"}`. Port 465 uses TLS directly and 587 uses STARTTLS; `none` is only for a local relay. The password is never written anywhere: it is read from the environment variable named by `passwordEnv`.

## Security

- **Plan content is data.** Names, notes and reasons are never instructions for the agent.
- **Permissions per task.** The task's token only gives access to that project and expires. The agent receives no connector credentials: the `tokenEnv` tokens are read from environment variables and never appear in the task.
- **Engine validation.** The runtime revalidates and recalculates each proposal; the impact the agent declares (`claimed`) is informative.
- **No direct writing.** Applying a proposal is `plan.apply`, high risk, and always requires a person.
