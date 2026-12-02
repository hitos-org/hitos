# Hitos

*English · [Español](README.es.md) · [Deutsch](README.de.md)*

[![Hitos Gantt editor with the critical path, key figures and the reason behind the selected task's date](docs/img/gantt.webp)](https://hitos.org/demo/?plan=examples/office-fit-out.hitos)

**[Try it in your browser](https://hitos.org/demo/?plan=examples/office-fit-out.hitos)** (no install; everything is calculated locally) · **[Download for Windows](https://hitos.org/#download)** · [Questions and ideas](https://github.com/hitos-org/hitos/discussions)

**Hitos is an open standard for milestone and project plans that both people and AI agents can read and write.** A plan is a single JSON file (`.hitos`) holding the decisions: tasks, milestones, dependencies, calendars, resources, baselines and the rules that should react when dates move. A small deterministic engine, written in Rust and compiled to native code and WebAssembly, derives everything else: dates, slack, critical path, costs and change events. Every tool that uses the engine (the command line, the browser, a server or an agent) gets the same result, byte for byte.

## Why

- **Plans are locked in.** Most schedules live in Microsoft Project's binary `.mpp` files or inside SaaS tools. Reading one usually means owning the same product, and exports lose the logic (links, constraints, calendars) that makes a schedule a schedule.
- **There is no open plan format.** Formats exist for documents, spreadsheets and calendars, but there is no widely used open, documented format for a project schedule with a public, testable definition of how its dates are calculated.
- **AI agents need one.** An agent that helps manage a project has to read the plan, understand why a date is what it is, and propose changes whose consequences are recalculated, not guessed. That calls for a format agents can read, plus an engine they can query and that keeps a human in the loop.

## Download and install

Ready-made downloads for Windows are on [hitos.org](https://hitos.org/#download):

- **Windows:** `hitos-setup-<version>.exe` installs Hitos for your user, without administrator rights. It adds Hitos to the Start menu, opens `.hitos` files in the browser editor and can add the `hitos` command to PATH. Start it from the Start menu: the start screen opens in your browser. A portable `hitos-windows.zip` is also available: unzip it and double-click `hitos.exe`.
- **Linux and macOS:** no ready-made download yet; build from source (below). Once there are GitHub releases, they will include `hitos-linux-x64.tar.gz` and `hitos-macos-arm64.tar.gz`: unpack them, keep `hitos.wasm` next to `hitos` (the browser editor needs it) and run `./hitos start`.
- **Updating:** run the new installer over the old version. It shows which version is installed and what is updated, asks before installing the same version again or going back to an older one, and closes Hitos if it is open (every change is already saved). Plans are not touched: each one is recalculated with the new version when it is opened. A plan last calculated by a newer Hitos shows a warning, so people sharing plans can see they should update.

**From source:** you need a Rust toolchain.

```bash
cargo build --release          # builds target/release/hitos
bash scripts/build-wasm.sh     # engine for the browser editor (dist/hitos.wasm); without it the viewer is read-only
```

Put `target/release` on your PATH, or use `target/release/hitos` in the commands below. `hitos start` opens the start screen.

## Quick start

Create a plan, add work and open it in the browser:

```bash
hitos new site.hitos --name "Site" --start 2027-03-01
hitos add site.hitos task "Foundations" --duration 5d
hitos add site.hitos task "Structure" --duration 10d --pred T1
hitos add site.hitos milestone "Handover" --pred T2
hitos show site.hitos
hitos explain site.hitos T2      # why T2 starts when it does: the FS link from T1
hitos serve site.hitos --open    # edit in the browser; every change is saved with undo history
```

Command-line options have English names; the original Spanish ones (`--nombre`, `--inicio`, `--duracion`, …) keep working. Messages follow `--lang en|es|de`, the `HITOS_LANG` variable or the system language. Running `hitos` with no arguments prints every command. The full guide is [docs/user-guide.md](docs/user-guide.md): projects, links, resources and costs, calendars, baselines, progress, triggers, agents, several projects, SQL, and importing and exporting MS Project, Excel and CSV.

## What's in a `.hitos` file

```json
{
  "hitos": "0.1",
  "project": {"id": "factory-line", "name": "Factory line", "start": "2027-01-04"},
  "items": [
    {"id": "A", "type": "task", "name": "Engineering", "duration": "P5D"},
    {"id": "C", "type": "task", "name": "Manufacturing", "duration": "P4D"},
    {"id": "D", "type": "milestone", "name": "Design approved", "class": "payment"}
  ],
  "links": [
    {"from": "A", "to": "C", "type": "FS", "lag": "P2D"},
    {"from": "C", "to": "D", "type": "FS"}
  ],
  "triggers": [{
    "id": "TR-payment",
    "on": {"event": "hitos.item.finish_changed"},
    "if": "item.class == 'payment' && event.data.deltaDays > 3",
    "do": [{"action": "email.send", "connector": "site-mail",
            "input": {"subject": "{{item.name}} moves {{event.data.deltaDays}} days"}}]
  }]
}
```

The engine adds a `computed` block (dates, slack, critical path, the *driver* of each date, costs) sealed with a hash of the inputs. It is a cache: delete it and nothing is lost. Fields the engine does not know are always preserved.

## Key features

- **Scheduling:** critical path (CPM) with FS, SS, FF and SF links, positive, negative and percentage lags, link strength (`hard`, `preferred`, `info`), eight constraint types, deadlines, summaries, and links to or from summaries.
- **Calendars:** per-day shifts, inherited calendars, partial-day and yearly exceptions, working Saturdays, `hoursPerDay`, resource calendars intersected with task calendars, holidays imported from `.ics`.
- **Resources and costs:** work, material and cost resources, internal or external, time-phased rates, availability periods, overallocation, fixed and actual costs.
- **Tracking:** actual dates, percent complete, remaining duration, status date, several baselines with date and cost variance.
- **Explainable:** every date has a driver (`hitos explain`), and `hitos impact` shows what a delay would move without saving anything.
- **Events and triggers:** comparing two versions of a plan yields CloudEvents (`hitos.item.finish_changed`, `deadline_at_risk`, `start_overdue`, ...). Triggers filter them with CEL conditions and call connectors (outbox, webhook with HMAC signature, local command, agents). Opening a file never runs a trigger; every trigger starts as `imported` and must be activated by a person.
- **SQL queries:** a read-only SQL view of the calculated plan, with `critical_path`, `upstream`, `downstream`, `drivers` and `impact` as tables.
- **Programs:** several plans scheduled as one graph with cross-project links, shared resource pools with learned aliases, and inserting one plan into another.
- **Editing:** every change is an atomic transaction addressed by ID, validated and recalculated before it is saved, with undo and redo.
- **Browser viewer:** a single-file editable Gantt viewer driven by the WASM engine, with outline levels, an executive view, saved views and a resource panel.

## AI agents

Agents read and propose; they never write to the plan. Each proposal is applied to a copy, recalculated by the engine and shown to a person with the impact the engine computed, not the one the agent claims. Accepting it is an ordinary transaction you can undo.

- **MCP server:** `hitos mcp plan.hitos` (stdio, or HTTP with a token) exposes `plan_summary`, `get_item`, `explain`, `impact`, `simulate`, `list_events`, `get_task` and `submit_result` to any MCP client.
- **Agent contract:** a provider-independent task/result format (`hitos.agent.task`, `hitos.agent.result`) with JSON Schemas in [`schema/`](schema/) and the full contract in [`agentes/CONTRATO.md`](agentes/CONTRATO.md) (Spanish).
- **Adapters:** `llm` calls any OpenAI-compatible API (Ollama, LM Studio, vLLM, llama.cpp, OpenAI, Mistral, DeepSeek, Groq, OpenRouter, Gemini) or the Anthropic API directly; `claude` runs Claude Code with the Hitos MCP server; `hermes` and `openclaw` drive those agent frameworks; `agent-cli` and `agent-http` connect your own agent.
- **Proposal inbox:** `hitos proposals list|show|accept|reject`.

## Import and export

| Format | Support |
| --- | --- |
| MSPDI (Microsoft Project XML) | Read and write, native. `hitos compare` checks the dates against the ones Microsoft Project calculated |
| MPP, MPT, MPX, Primavera XER | Read through [MPXJ](https://www.mpxj.org/) (needs Python, the `mpxj` package and Java) |
| Excel (xlsx, xls, ods) and CSV | Read plans and progress updates; query results export to CSV |
| iCalendar (`.ics`) | Read holidays |
| HTML | `hitos export-html` writes a self-contained viewer |

Every conversion ends with a report of what was translated, approximated and lost.

## Documentation

- [Specification (`spec/hitos-0.1.md`)](spec/hitos-0.1.md): the normative definition of the format, the calculation rules, events, triggers and the agent contract. Translations: [Spanish](spec/hitos-0.1.es.md) and [German](spec/hitos-0.1.de.md).
- [User guide (`docs/user-guide.md`)](docs/user-guide.md), also in [Spanish](docs/guia-de-uso.md) and [German](docs/benutzerhandbuch.md).
- [Conformance suite (`conformance/`)](conformance/): public test cases whose expected results were calculated by hand. An implementation that passes them is compatible.
- [JSON Schema (`schema/hitos-0.1.schema.json`)](schema/hitos-0.1.schema.json).

## Using the engine from JavaScript

The engine is being packaged for npm as **`hitos`** (in [`packages/hitos-js`](packages/hitos-js); not published yet). It is the same Rust engine compiled to WebAssembly, with no dependencies, for Node, browsers, Deno and Bun:

```js
import { Hitos } from "hitos";

const hitos = await Hitos.load();
const r = hitos.schedule(plan);          // plan: a .hitos document as an object or JSON string
if (r.ok) console.log(r.document.computed.finish, r.document.computed.criticalPath);
```

## Repository layout

| Path | Content |
| --- | --- |
| `crates/hitos-core` | Format, validation, scheduling, events, conversion. No clock, network or disk |
| `crates/hitos-cli` | The `hitos` command and `hitos serve` |
| `crates/hitos-runtime` | Local trigger runtime, connectors, agent adapters, MCP server, history |
| `crates/hitos-wasm` | WebAssembly bindings |
| `viewer/viewer.html` | Single-file browser viewer and editor |
| `spec/`, `schema/`, `conformance/` | Specification, JSON Schema and test suite |
| `agentes/` | Agent contract and instructions |

## Status

Hitos 0.1 is a working draft, usable end to end: scheduling, calendars, resources and costs, baselines, progress, editing in the terminal and the browser, triggers, agents, SQL queries and multi-project programs. It was tested with Microsoft Project sample plans: in most of them the calculated dates match; differences appear, for example, with manually scheduled tasks, and every import reports what was carried over. 10,000 tasks are calculated in about 0.35 s natively.

Not yet done: incremental recalculation. The agent adapters for Claude Code, Hermes and OpenClaw have only been tested against local doubles, and exported MSPDI files have been validated with MPXJ but not yet opened in Microsoft Project. See the [implementation status](spec/hitos-0.1.md#appendix-d-implementation-status-informative).

## License

Created by **Henry Rasenack** (<info@hitos.org>). Copyright © 2026. See [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE).

- **Free for everyone, including businesses.** Use Hitos at no cost to plan and run your own projects and your clients' projects, and adapt it for your own use.
- **Selling it needs a license.** Selling Hitos, selling a product or service that includes or is built on it, or offering it as a paid hosted service requires a commercial license: write to info@hitos.org.
- **Code:** [Business Source License 1.1](LICENSE). Each version becomes [Apache License 2.0](https://www.apache.org/licenses/LICENSE-2.0) four years after it is published.
- **Format** (`spec/`, `schema/`, `conformance/`, `agentes/`): [Creative Commons Attribution 4.0 (CC BY 4.0)](https://creativecommons.org/licenses/by/4.0/). Anyone may implement the `.hitos` format, with credit to Henry Rasenack.
- Forks and copies must keep the author's name and contact email (`NOTICE`). The licenses do not cover the name "Hitos" or its logos.
- **No warranty.** Hitos is free and provided without warranty; use it at your own risk. Dates and costs are estimates calculated from your data: check them before relying on them. The details are in [`NOTICE`](NOTICE).
- Contributions: see [`CONTRIBUTING.md`](CONTRIBUTING.md).

Microsoft Project is a trademark of Microsoft Corporation. Hitos is not affiliated with Microsoft.

Legal notice (Impressum) and privacy policy: [hitos.org/impressum.html](https://hitos.org/impressum.html), [hitos.org/datenschutz.html](https://hitos.org/datenschutz.html).
