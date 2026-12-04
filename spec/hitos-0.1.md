# Hitos 0.1 — File Format and Engine Specification

*English · [Español](hitos-0.1.es.md) · [Deutsch](hitos-0.1.de.md)*

| | |
| --- | --- |
| **Version** | 0.1 (draft) |
| **Date** | 2026-11-04 |
| **Status** | Working draft. Pre-1.0: incompatible changes are still possible (see §3.3). |
| **Normative language** | English. Spanish and German translations are kept in [`hitos-0.1.es.md`](hitos-0.1.es.md) and [`hitos-0.1.de.md`](hitos-0.1.de.md); if they differ, this text prevails. |
| **Schema** | [`schema/hitos-0.1.schema.json`](../schema/hitos-0.1.schema.json) (JSON Schema 2020-12) |
| **Test suite** | [`conformance/`](../conformance/) |
| **Author** | Henry Rasenack. Copyright © 2026. |
| **License** | This specification text is licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). |

## Abstract

Hitos is an open file format (`.hitos`) for project plans built around milestones, rich dependency relationships and triggers, together with the rules an engine uses to compute them. A `.hitos` file is a single JSON document that stores the decisions of a plan (tasks, links, calendars, resources, baselines, rules); dates, slack, critical path, costs and events are derived from it deterministically, so that any conforming engine (web, command line, desktop or server) computes exactly the same result. The format is designed to be read and written by people, by programs and by AI agents.

## Contents

1. [Introduction](#1-introduction)
2. [Architecture (informative)](#2-architecture-informative)
3. [Document format](#3-document-format)
4. [Field reference](#4-field-reference)
5. [Related files](#5-related-files)
6. [Validation and diagnostics](#6-validation-and-diagnostics)
7. [Scheduling](#7-scheduling)
8. [Transactions](#8-transactions)
9. [Events](#9-events)
10. [Triggers and connectors](#10-triggers-and-connectors)
11. [Agent contract](#11-agent-contract)
12. [Queries](#12-queries)
13. [Conversion](#13-conversion)
14. [Conformance](#14-conformance)
15. [Security considerations](#15-security-considerations)
16. [Privacy considerations](#16-privacy-considerations)
17. [Media type and file extensions](#17-media-type-and-file-extensions)
18. [References](#18-references)
- [Appendix A. Worked example (informative)](#appendix-a-worked-example-informative)
- [Appendix B. Command line (informative)](#appendix-b-command-line-informative)
- [Appendix C. Local runtime (informative)](#appendix-c-local-runtime-informative)
- [Appendix D. Implementation status (informative)](#appendix-d-implementation-status-informative)
- [Appendix E. Open issues (informative)](#appendix-e-open-issues-informative)

---

## 1. Introduction

### 1.1 Scope

Version 0.1 covers: one project per file; critical path scheduling (CPM); calendars with inheritance and exceptions; constraints and deadlines; resources, assignments and costs; baselines; progress tracking; events derived from plan changes; triggers; an agent contract; multi-project programs and shared resource pools; and conversion from and to Microsoft Project (MSPDI).

Out of scope for 0.1, with room reserved in the model: Monte Carlo simulation, real-time concurrent editing and a database-backed multi-user store.

### 1.2 Notational conventions

The key words **MUST**, **MUST NOT**, **REQUIRED**, **SHALL**, **SHALL NOT**, **SHOULD**, **SHOULD NOT**, **RECOMMENDED**, **MAY** and **OPTIONAL** are to be interpreted as described in BCP 14 ([RFC 2119], [RFC 8174]) when, and only when, they appear in all capitals.

Sections and appendices marked *(informative)* do not contain requirements. Everything else is normative. Examples are informative unless stated otherwise.

In formulas, `p` is the predecessor of a link, `s` its successor and `lag` its lag; `ES`, `EF`, `LS`, `LF` are early start, early finish, late start and late finish.

### 1.3 Design principles (normative)

A conforming implementation MUST respect the following principles; later sections make them precise.

1. **Determinism.** The same inputs, options and engine version MUST produce the same `computed` block, byte for byte.
2. **Separation.** Inputs are the source of truth. The `computed` block is a disposable cache; deleting it MUST NOT lose information.
3. **Opening never executes.** Reading, validating, scheduling or displaying a file MUST NOT trigger actions, network access or code execution.
4. **No secrets.** A file stores connection aliases, never credentials.
5. **No silent loss.** An engine MUST preserve fields it does not understand, and every conversion MUST report what it could not carry over.
6. **Explainability.** Every computed date MUST be traceable to the link, constraint, calendar, actual date or status date that determined it (its *driver*).
7. **Side-effect-free core.** Calculation MUST NOT read the clock, network or disk. The status date and any other external fact enter as data.

### 1.4 Terminology

- **Item:** a task, milestone or summary in `items`.
- **Leaf:** a task or milestone (an item that is not a summary).
- **Working minute:** a minute inside a working period of the applicable calendar.
- **Engine:** an implementation of the calculation rules of this document.
- **Runtime:** the component that executes triggers and owns activations, credentials and the run log. It is not part of the file.

## 2. Architecture (informative)

Hitos is one core, written once and compiled for every platform, coordinating seven engines. User interfaces never implement scheduling rules; they ask the core.

```mermaid
flowchart TB
  UI["Interfaces: CLI · web viewer (WASM) · desktop · server · MCP"] --> CORE["Core (hitos-core)"]
  CORE --> V["Validation"]
  CORE --> S["Scheduling"]
  CORE --> Q["Query"]
  CORE --> T["Triggers"]
  CORE --> C["Conversion"]
  CORE --> P["Persistence"]
  CORE --> W["Views"]
  T -. "connectors (runtime)" .-> EXT["Outside world: webhooks, agents, programs"]
  C -. "files" .-> FMT["MSPDI, MPP via MPXJ, Excel, CSV, iCalendar"]
  P -. "disk / database" .-> STORE[".hitos files, history"]
```

- **Validation, scheduling and query** are pure: no clock, network or disk.
- **Triggers, conversion and persistence** are the only engines that touch the outside world, and only through the runtime or the host program, never while a file is merely opened.
- **Views** turn data into a presentation structure and leave drawing to the interface.

## 3. Document format

### 3.1 Encoding

A `.hitos` document MUST be a single JSON text ([RFC 8259]) encoded in UTF-8 whose top-level value is an object. Implementations SHOULD write it without a byte order mark.

### 3.2 Top-level structure

| Member | Required | Kind | Content |
| --- | --- | --- | --- |
| `hitos` | yes | input | Format version (§3.3) |
| `project` | yes | input | Identity, start, calendar, status date, active baseline, currency (§4.2) |
| `calendars` | no | input | Working time definitions (§4.3) |
| `items` | yes | input | Tasks, milestones and summaries (§4.4) |
| `links` | no | input | Dependency relationships (§4.5) |
| `resources` | no | input | People, equipment, materials and cost resources (§4.6) |
| `assignments` | no | input | Resources assigned to tasks (§4.7) |
| `baselines` | no | input | Frozen dates and costs (§4.8) |
| `triggers` | no | input | Event-driven rules (§4.9) |
| `views` | no | input | Saved views (§4.10) |
| `extensions` | no | input | Namespaced third-party data (§4.11) |
| `subprojects` | no | input | Only in a program document (§5.1) |
| `computed` | no | cache | Results of the last calculation (§4.12) |

### 3.3 Versioning and unknown fields

- The `hitos` member MUST be a string `"MAJOR.MINOR"`. This document defines `"0.1"`.
- The format follows semantic versioning: a new minor version only adds optional members and rules that do not change the result of documents valid under the previous minor version; a new major version may break compatibility. While MAJOR is `0`, a minor version MAY include incompatible changes, which MUST be listed in its specification.
- An engine that does not support the major version of a document SHOULD NOT calculate it and MAY open it read-only (`HIT-E002`). A document with a newer minor version than the engine supports is calculated with the warning `HIT-Q001`: it may use members or rules the engine does not know.
- `computed.engine` names the engine that wrote the cache. A cache written by another engine or version MUST be treated as stale and recalculated before it is used for editing; an interface SHOULD warn when that engine is newer than its own, because people sharing the plan may see different figures.
- Implementations MUST preserve members they do not understand (at any level, including inside items, resources and triggers) when they read and write a document, and MUST NOT reorder array elements whose order is meaningful (`items`, `links`, `calendars[].exceptions`, `resources[].availability`). Member order inside objects SHOULD be preserved.
- New members defined by third parties SHOULD go in `extensions` (§4.11) rather than at the top level.

### 3.4 Time, quantities and identity

- **Instants** are local project time written `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM`, without seconds or offset. `project.timezone`, if present, is an IANA time zone name that tells consumers how to place the plan on a global timeline; calculation does not convert time zones.
- **Date-only instants** mean the start of that day (00:00) in start-like fields (`project.start`, `actualStart`, `SNET`/`SNLT`/`MSO` dates, `baselines[].items[].start`, availability and rate `from`), and the end of that day (24:00) in finish-like fields (`deadline`, `actualFinish`, `FNET`/`FNLT`/`MFO` dates, `baselines[].items[].finish`).
- **Durations** are ISO 8601-style working-time durations restricted to the grammar `-?P(nD)?(T(nH)?(nM)?)?` with integer `n` (for example `P5D`, `PT4H`, `P1DT2H30M`). `W`, `Y`, month and second designators and fractions are not allowed. `P1D` equals the `hoursPerDay` of the applicable calendar (§4.3). A negative sign is only meaningful for lags.
- **Internal arithmetic** MUST use integer working minutes. Money MUST be handled as integer cents (amounts are rounded to the nearest cent, halves away from zero) and resource units as integer thousandths (`1` = `100%` = 1000). Engines MUST NOT use floating point for date arithmetic.
- **Units** are written either as a number (`1` = one full-time unit, `0.5` = half) or as a percentage string (`"50%"`).
- **IDs** are non-empty strings, unique within their collection, permanent and never reused. A row number is not an identifier. An ID MUST NOT be changed by an edit (§8).

### 3.5 Input hash and the computed cache

- `computed.inputHash` is `"sha256:"` followed by the lowercase hexadecimal SHA-256 of the canonical serialization of the whole document **without** its `computed` member.
- The canonical serialization follows the JSON Canonicalization Scheme ([RFC 8785]): no insignificant whitespace, object members sorted by the UTF-16 code units of their names, and numbers in their shortest form, so that `40.0` and `40` hash identically.
- A consumer MUST ignore (treat as absent) a `computed` block whose `inputHash` does not match the document, and SHOULD recalculate it or present it as stale.
- `computed` MUST NOT be used as input to any calculation.

## 4. Field reference

Unless stated otherwise, every member listed here is optional. Defaults are given in parentheses.

### 4.1 `hitos`

String; the format version, `"0.1"`.

### 4.2 `project`

| Field | Type | Rule |
| --- | --- | --- |
| `id` | string | Project identifier; used in event `source` (§9). SHOULD be globally unique (for example a UUID). |
| `name` | string | Display name. |
| `start` | instant | **Required.** No task starts before the first working minute at or after this instant. |
| `calendar` | string | Project calendar ID (`"standard"`). |
| `statusDate` | instant | The "as of" date for progress (§7.7) and time events (§9). |
| `timezone` | string | IANA zone name; informative for consumers (§3.4). |
| `currency` | string | ISO 4217 code for every amount in the file. |
| `baseline` | string | ID of the active baseline (§4.8). Unknown ID: `HIT-R005`. |
| `review` | object | Thresholds of the plan review (§6.2): `maxDurationDays`, `maxLagDays`, `nearCriticalDays`, `projectSlipDays`, `milestoneSlipDays`, `progressTolerance`, `groupAbove`, `deadlineClasses`, `ignore`. |

### 4.3 `calendars`

A calendar defines when work happens. The project, each item and each resource MAY use a different one. The calendar `standard` is always defined: Monday to Friday, `08:00-12:00` and `13:00-17:00`; a document MAY redefine it.

```json
{
  "id": "ana", "name": "Ana",
  "base": "office",
  "workdays": [1, 2, 3, 4, 5],
  "shifts": ["08:00-12:00", "13:00-17:00"],
  "week": {"5": ["08:00-14:00"], "6": []},
  "hoursPerDay": 8,
  "exceptions": [
    {"name": "Public holiday", "date": "2027-03-19"},
    {"name": "Christmas Eve", "every": "year", "date": "12-24", "shifts": ["08:00-12:00"]},
    {"name": "Vacation", "from": "2027-08-02", "to": "2027-08-13"}
  ]
}
```

| Field | Type | Rule |
| --- | --- | --- |
| `id` | string | **Required.** Missing: `HIT-E011`. |
| `name` | string | Display name. |
| `workdays` | int[] | Working days of the week, `1` = Monday … `7` = Sunday (`[1,2,3,4,5]`). |
| `shifts` | string[] | Working periods `"HH:MM-HH:MM"` of each working day, ascending and non-overlapping, end ≤ `24:00` (`["08:00-12:00","13:00-17:00"]`). Invalid: `HIT-E012`. |
| `week` | object | Per-weekday override, keys `"1"`…`"7"`; `[]` makes that day non-working. Applied after `workdays`/`shifts`. |
| `hoursPerDay` | number | Length of `P1D` in hours, `0 < h ≤ 24`. Default: the longest day of the resolved week. |
| `exceptions` | object[] | One day (`date`: `YYYY-MM-DD`), a range (`from`, `to`, at most ~10 years) or every year (`every: "year"`, `date: "MM-DD"`). Without `shifts` the day is non-working; with `shifts` it has those hours, which can also make a normally free day (a Saturday) working. A dated exception wins over a yearly one on the same day. |
| `holidays` | instant[] | Shorthand for non-working single-day exceptions. |
| `base` | string | Inherit week, `workdays`, `shifts`, `hoursPerDay` and exceptions from another calendar (§7.3). Unknown or circular base: `HIT-E014`. |

A calendar whose resolved week and exceptions contain no working time is invalid (`HIT-E013`).

### 4.4 `items`

| Field | Type | Rule |
| --- | --- | --- |
| `id` | string | **Required**, unique (`HIT-E006`, `HIT-R002`). |
| `type` | `"task"`, `"milestone"`, `"summary"` | **Required** (`HIT-E007`). |
| `name` | string | Display name. |
| `parent` | string | ID of a summary (`HIT-R003` if missing, `HIT-G002` if not a summary or circular). Order in `items` is the outline order. |
| `duration` | duration | **Required for tasks** (`HIT-E008`); ignored for milestones and summaries. `P0D` is allowed. |
| `calendar` | string | Item calendar (project calendar). Unknown: `HIT-R001`. |
| `constraint` | object | `{"type": ASAP\|ALAP\|SNET\|SNLT\|FNET\|FNLT\|MSO\|MFO, "date": instant}`; `date` is required except for ASAP/ALAP (`HIT-E017`). |
| `deadline` | instant | Target finish; never moves the item (§7.6). |
| `actualStart`, `actualFinish` | instant | Actual dates; `actualFinish` requires `actualStart` (`HIT-E010`). |
| `percentComplete` | int 0–100 | Duration percent complete (`HIT-E010` if out of range). |
| `remainingDuration` | duration | Re-estimated remaining work (`HIT-E019`). |
| `levelingDelay` | duration | Resource leveling delay, in elapsed time: `D` is 24 hours (§7.13, `HIT-E022`). Written by leveling. |
| `fixedCost` | number | Fixed cost in project currency. |
| `fixedCostAccrual` | `start`, `prorated`, `end` | When the fixed cost counts in time (`prorated`) (§7.9.1, `HIT-E030`). |
| `actualCost` | number | Declared actual cost: what has been spent; the item's cost is this plus the remaining cost (§7.9). |
| `useResourceCalendars` | boolean | Schedule with the calendars of assigned work resources (`true`). |
| `class` | string | Free classification used by queries and triggers (for example `"payment"`). |
| `color` | string | Display colour of the item's bar, `#rrggbb`. Presentation only: it never affects calculation; viewers MAY ignore it. |
| `responsible` | string | ID of the resource that answers for the item (§7.14); on a summary, also for the items it contains that have none. It need not be assigned. Unknown resource: `HIT-R003`; not a string: `HIT-E023`. |
| `blocked` | boolean or string | The item cannot progress for a reason the plan does not show; a string is the reason (`"Permit missing"`). It never moves dates (§7.14). Other values: `HIT-E023`. |
| `notes` | string | Free text. Untrusted data for agents (§15). |

Summaries MAY carry assignments: they work the whole span of the summary (§7.9), as a supervisor does over a phase. Their `duration`/`constraint` have no effect in 0.1.

### 4.5 `links`

| Field | Type | Rule |
| --- | --- | --- |
| `from`, `to` | string | **Required.** Item IDs (`HIT-R003`). `from` = `to` is a cycle (`HIT-G001`). |
| `type` | `FS`, `SS`, `FF`, `SF` | (`FS`). Other values: `HIT-E014`. |
| `lag` | duration or `"n%"` | (`P0D`). May be negative. `n%` is a percentage of the predecessor's duration (`HIT-E015`). |
| `lagCalendar` | string | Calendar used to count the lag (successor's calendar). |
| `strength` | `hard`, `preferred`, `info` | (`hard`) (`HIT-E016`), §7.4. |
| `reason` | string | Why the link exists. |

A link is identified by its `(from, to)` pair; there SHOULD be at most one link per pair.

### 4.6 `resources`

```json
"resources": [{
  "id": "ana", "name": "Ana López", "type": "work", "kind": "internal",
  "email": "ana@example.com", "calendar": "ana", "maxUnits": 1,
  "availability": [{"from": "2027-03-15", "to": "2027-04-30", "units": "50%"}],
  "rates": [{"hour": 40, "perUse": 10}, {"from": "2027-07-01", "hour": 44}]
}]
```

| Field | Type | Rule |
| --- | --- | --- |
| `id` | string | **Required**, unique (`HIT-E030`, `HIT-R002`). |
| `name` | string | Display name (the ID). |
| `type` | `work`, `material`, `cost` | (`work`) (`HIT-E030`). |
| `kind` | `internal`, `external` | Own staff or third party (`internal`) (`HIT-E030`). |
| `calendar` | string | Resource calendar (project calendar for load; §7.3 for scheduling). |
| `maxUnits` | units | Capacity, `1` = one person full time (`1`). MUST be positive (`HIT-E031`). |
| `availability` | object[] | `{from?, to?, units}` periods (dates, `from ≤ to`, `units ≥ 0`; `HIT-E031`). On a given day the **last** listed period containing it applies; outside all periods, `maxUnits`. |
| `rates` | object[] | `{from?, hour, overtime, perUse, perUnit}`: hourly rate, overtime hourly rate, per-use cost and per-unit cost for materials. Each rate applies from its `from` (the first one from the beginning of time) (`HIT-E032`). |
| `accrue` | `start`, `prorated`, `end` | When the resource's cost counts in time (`prorated`) (§7.9.1, `HIT-E030`). |
| `unit` | string | Unit of measure of a material (`"m3"`). |
| `email`, `company`, `group`, `code` | string | Contact and matching data (§5.2, §16). |
| `aliases` | string[] | Alternative names learned when matching resources (§5.2). |

### 4.7 `assignments`

| Field | Type | Rule |
| --- | --- | --- |
| `task` | string | **Required.** A task, milestone or summary ID (`HIT-R003`). |
| `resource` | string | **Required.** Resource ID (`HIT-R003`). The pair `(task, resource)` is unique (`HIT-R002`). |
| `units` | units | Work resources: allocation (`1`); MUST be positive (`HIT-E033`). |
| `quantity` | number | Material resources: quantity in the resource's `unit`. |
| `amount` | number | Cost resources: amount. |
| `overtimeWork` | number | Work resources: hours of the assignment's work paid at the `overtime` rate. It changes neither dates nor work. Not negative (`HIT-E033`). |
| `actualWork` | number | Work resources: hours actually worked (§7.9). Not negative (`HIT-E033`). |

### 4.8 `baselines`

A baseline stores only the dates and cost of each item, not a copy of the plan. Several baselines MAY coexist; `project.baseline` selects the active one.

```json
"baselines": [{"id": "BL0", "name": "Contract", "statusDate": "2013-10-01T08:00", "items": {
  "T18": {"start": "2013-10-04T08:00", "finish": "2013-10-22T17:00", "duration": "P13D", "cost": 5200, "workHours": 104}}}]
```

| Field | Type | Rule |
| --- | --- | --- |
| `id` | string | **Required**, unique (`HIT-E020`, `HIT-R002`). |
| `name` | string | Display name. |
| `statusDate` | instant | Status date when frozen. |
| `items` | object | Map item ID → `{start, finish, duration?, cost?, ownCost?, workHours?}`. `start` and `finish` are required (`HIT-E020`). `ownCost`: for a summary with its own assignments, the cost of those assignments (§7.9, §7.12). An item absent from the map has no variance; that is not an error. |

### 4.9 `triggers`

```json
{
  "id": "TR-payment-moves",
  "name": "Payment milestone moves more than 3 days",
  "on": {"event": "hitos.item.finish_changed", "target": "D"},
  "if": "item.class == 'payment' && event.data.deltaDays > 3",
  "do": [
    {"action": "email.send", "connector": "site-mail",
     "input": {"subject": "{{item.name}} moves {{event.data.deltaDays}} days"}}
  ],
  "approval": {"required": false}
}
```

| Field | Type | Rule |
| --- | --- | --- |
| `id` | string | **Required.** |
| `name` | string | Display name. |
| `on.event` | string | An event type from §9.2. Unknown: `HIT-T008`, trigger blocked. |
| `on.target` | string | Only events whose `subject` is this item ID. |
| `if` | string | CEL condition (§10.2); absent = `true`. Invalid: `HIT-T009`, trigger blocked. |
| `do` | object[] | Actions `{action, connector, input}`; `connector` is an **alias** resolved by the runtime (§10.4). |
| `approval.required` | boolean | Require a human approval even for low or medium risk (`false`). |

A trigger MUST NOT contain secrets: any member name containing `password`, `secret`, `token`, `apikey`, `api_key` or `credential` (case-insensitive) is an error (`HIT-T007`).

### 4.10 `views`

A saved view is a presentation request, independent of the interface that draws it.

| Field | Type | Rule |
| --- | --- | --- |
| `id` | string | **Required.** |
| `name` | string | Display name. |
| `columns` | string[] | Column keys to show (for example `name`, `start`, `finish`, `total_slack`). |
| `outlineLevel` | integer | Show summaries down to this level. |
| `filter` | string | In 0.1: `milestone`, `critical`, `negative` (negative slack) joined with `or`. |
| `query`, `layout`, `groupBy` | string | Reserved for SQL-defined views (`query`, §12), layouts such as `"timeline"` and grouping. Implementations MUST preserve them. |

### 4.11 `extensions`

An object whose member names are namespaces (a reverse domain name or a registered product name, for example `"com.example.erp"` or `"msproject"`). Each value is free JSON. Engines MUST preserve extensions they do not understand and MUST NOT let them change calculation results.

### 4.12 `computed`

Written by the scheduling engine (§7). All instants are written `YYYY-MM-DDTHH:MM`; slack and variance in days are working days of the relevant calendar (`minutes / minutes per day`).

| Field | Content |
| --- | --- |
| `engine` | Engine name and version, for example `"hitos-core/0.1.0"`. |
| `inputHash` | §3.5. |
| `options` | Non-default scheduling options used (§7.1). |
| `finish` | Project finish: the latest early finish of all leaves. |
| `criticalPath` | Critical leaf IDs ordered by early start, ties in topological order. |
| `baseline`, `baselineFinish`, `finishVarianceDays` | Active baseline, its latest finish and the project finish variance (positive = late), in the project calendar; `null` without a baseline. |
| `cost`, `actualCost`, `workHours`, `currency`, `baselineCost`, `costVariance` | Project totals, present when the plan has costs or assignments. |
| `costByKind` | `{internal, external, fixed}`: the project cost of own resources, of third parties (`kind: external`) and fixed costs (§7.9). |
| `plannedValue`, `earnedValue`, `scheduleVariance`, `earnedCostVariance`, `spi`, `cpi`, `eac`, `vac` | Project earned value (§7.12), with a status date and an active baseline that has costs. |
| `items` | Map item ID → result (below). |
| `calendars` | Map calendar ID → resolved calendar (below). |
| `resources` | Map resource ID → load (below); present when there are work assignments. |

`computed.items[<id>]` for a leaf: `start`, `finish`, `lateStart`, `lateFinish`, `totalSlackMinutes`, `freeSlackMinutes`, `totalSlackDays`, `critical`, `driver` (`{"kind": "project_start" | "status_date" | "actual" | "constraint" | "link", "type"?, "from"?}`), `remainingMinutes` (work still to do, in working minutes of the item's calendar: 0 when completed, from the resume point to `finish` when started, the duration when not started) and, for a started, unfinished item, `resume` (the instant its remaining work resumes, §7.7); with costs: `cost`, `actualCost`, `remainingCost`, `workHours`, `assignments` (`[{resource, workHours, cost, actualCost, actualWorkHours?}]`), `baselineCost`, `costVariance`; with an active baseline: `baselineStart`, `baselineFinish`, `startVarianceDays`, `finishVarianceDays`; with earned value (§7.12) and a baseline cost: `plannedValue`, `earnedValue`, `scheduleVariance`, `earnedCostVariance`, `spi`, `cpi`, `eac`, `vac`. For a summary: `start`, `finish`, `summary: true`, plus the cost and baseline fields.

Every item, leaf or summary, also has `row`: its row number, starting at 1, in outline order (each item followed by the items it contains, siblings in the order of `items`; a `parent` that does not exist counts as the first level). Interfaces **SHOULD** show this number (like the ID column of Microsoft Project) and **SHOULD** read a plain number typed where an item is expected (for example in a predecessors column) as this row number. Links and every other reference still use the item ID, so inserting, moving or deleting items renumbers rows without changing any link.

`computed.calendars[<id>]`: `week` (`"1"`…`"7"` → shifts), `hoursPerDay`, `hoursPerWeek`, `base` and `exceptions` (effective exceptions, each with `source`, the calendar it comes from). Interfaces SHOULD use it instead of resolving inheritance themselves.

`computed.resources[<id>]`: `workHours`, `cost`, `actualCost`, `peakPercent` (highest daily load in percent of one full-time unit), `overallocatedDays` and `firstOverallocation`.

## 5. Related files

### 5.1 Program

A program is a `.hitos` document with `subprojects` instead of its own tasks. It combines several plans into one graph without copying them.

```json
{"hitos": "0.1", "project": {"id": "port", "name": "Port", "start": "2027-01-04"},
 "subprojects": [{"id": "north", "source": "north.hitos"},
                 {"id": "south", "source": "south.hitos", "lastKnown": {"start": "2027-01-04T08:00", "finish": "2027-03-12T17:00"}}],
 "links": [{"from": "north:M3", "to": "south:E1", "type": "FS"}]}
```

- Subproject IDs MUST NOT contain `:`, `/` or `~` (`HIT-M010`). In 0.1 a subproject MUST be a plan, not a program (`HIT-M012`).
- Cross-project links use `<subproject>:<item>` (`HIT-M013`).
- Combining produces an ordinary Hitos document in which each subproject is a level-1 summary and its items are prefixed `<subproject>:`. The subproject files are not modified.
- An unavailable subproject uses its `lastKnown` dates and is flagged as stale (`HIT-M001`); its links become informative. Without `lastKnown` it is an error (`HIT-M011`). Triggers of subprojects are not combined (`HIT-M004`).
- Interfaces call a program a **portfolio** when they show it as an overview of its plans (§7.15). `project.portfolio` holds the thresholds of that overview.

### 5.2 Resource pool (`.hitos-pool`)

A JSON document `{"hitosPool": "0.1", "resources": [...]}` holding resources shared between plans and their learned `aliases`. When a plan is matched against a pool, each resource is compared by e-mail, accent- and case-insensitive name, aliases, diminutives and similarity. An implementation MUST NOT merge two resources without a human decision, except when their e-mail addresses are identical.

### 5.3 Package (`.hitosz`)

A ZIP archive containing `plan.hitos`, an `attachments/` folder and `manifest.json`. The manifest lists each attachment with its SHA-256 hash; a reader MUST report any attachment whose hash does not match or that is missing. *(Defined, not yet implemented; see Appendix D.)*

### 5.4 History and runtime state (informative)

Implementations keep editing history and runtime state **outside** the plan, next to it: the reference implementation uses `.hitos-history/<file>/` for undo/redo and `.hitos-runtime/<project id>/` for trigger activations, run log and connectors (Appendix C). Copying a `.hitos` file therefore never copies an authorization.

### 5.5 Cross-project references

*(Defined for 0.2; implemented except master mode and sending requests through connectors; see Appendix D. A 0.1 reader preserves these members without interpreting them, §3.3.)*

A plan can show other plans alongside its own tasks and link to them without copying them. Each plan remains the owner of its data: changes in the original are visible to whoever references it, and nobody changes another plan without being able to write its file.

```json
{"hitos": "0.2",
 "project": {"id": "north-site", "name": "North site", "start": "2027-03-01", "owner": "Ana Pérez"},
 "references": [{"id": "assembly", "project": "3f2a9c1e-5b7d-4e2a-9c1f-8d6e4b2a7c10", "source": "../assembly/assembly.hitos"}],
 "items": [{"id": "T12", "name": "Mechanical assembly", "duration": "5d",
            "publish": {"key": "mechanical-assembly", "as": "needs", "from": "assembly#parts-on-site"}}],
 "links": [{"from": "assembly#parts-on-site", "to": "T12", "type": "FS"}]}
```

**Identity and numbering.**
- A project is identified by `project.id`, not by the path of its file. `source` only says where to find it: changing it changes no link.
- Each reference also has a short local name, its `id` (`assembly`), chosen by whoever adds it. Outside its plan, a published item is named `<reference>#<key>`, and any item, when shown or edited together with other plans, `<reference>:<id>`. The `project.id` can thus be a UUID that nobody has to type.
- `row` (§4.12) is presentation only. In a view with several plans it runs continuously and the interface SHOULD also show each row's project. A row number MUST NOT be stored in any plan.

**`references`**: array of objects.

| Field | Type | Meaning |
| --- | --- | --- |
| `id` | string | **Required.** Short local name: without `:`, `#`, `/` or `~`, not repeated and different from the IDs of own items (`HIT-M020`). |
| `project` | string | **Required.** `project.id` of the referenced plan, which identifies it even if it is renamed or moved (`HIT-M020` if missing). If the file read has another one, also `HIT-M020`, and `cache` is used. |
| `source` | string | Path relative to the file that holds the reference. |
| `refresh` | `auto`, `manual` | `auto` (default): re-read on open and, while open, every time the file changes. `manual`: a fixed copy until the user asks to refresh it. |
| `edit` | boolean | `true`: master mode (below). Default `false`: read-only. |
| `cache` | object | What was seen on the last read: `readAt` (UTC instant, ISO 8601), the project's `name` and `items`, its visible items with `id`, `type`, `name`, `parent`, `start`, `finish`, `percentComplete` and `publish`. Written by the implementation. |

A referenced plan is scheduled with its own `cache`, without reading further files: two plans MAY reference each other without creating a loop.

Items of other plans exist only in the calculation: the engine publishes them in `computed.items` as `<reference>:<id>`, after the own items and under a `<reference>` summary, and describes them in `computed.references`. The document MUST NOT contain them. They enter with fixed dates, their warnings are not repeated in this plan, and they count neither for its finish nor for its critical path: a plan finishes when its own items finish.

**Publication**: `items[].publish`.

| Field | Type | Meaning |
| --- | --- | --- |
| `key` | string | **Required.** Public name, unique in the plan, without `:`, `#`, `/` or `~` (`HIT-M021`). It does not change when the item's `id` or name changes. |
| `as` | `delivers`, `needs` | `delivers`: other plans may depend on this item. `needs`: this item depends on something outside. |
| `from` | string | Only with `needs`: the `<reference>#<key>` it depends on, if known. |

`project.share` decides what whoever references the plan sees: `full` (default) shows all its items; `published` only the published ones and the summaries that contain them, for instance to share with someone outside. Neither is a protection: whoever can read the file can see all of it. The interface SHOULD show each referenced plan collapsed and distinguish its published items. The cache also keeps `start` and `finish` of the whole plan: a plan that publishes nothing is shown as a single item with those dates. Costs, rates, resources, emails and notes are never copied to `cache` (§16).

**Cross-project links.**
- A link in `links` MAY have an item of a referenced plan as its `from` or `to`: `<reference>#<key>` if it is published, or `<reference>:<id>` if not. The other end MUST be an own item: no links are created inside another plan (`HIT-M022`).
- Linking to an unpublished item is allowed with a warning (`HIT-M027`): it is part of the other plan's internal planning, which may change or disappear without its owner knowing that someone depends on it. Published items are commitments and the interface SHOULD recommend them.
- If the external end is the predecessor, its dates are fixed input, like actual data: they move the own item and are not recalculated.
- If the external end is the successor, it MUST NOT move. If the own item finishes too late for it, the engine reports `HIT-M023` with the days of delay in the own item's calendar, and its slack is negative. It only moves if its owner accepts the link in their own plan (link requests, below).
- When a link with another plan is added, the implementation SHOULD offer to publish the own item (`needs` if it depends, `delivers` if the other depends on it), so that the other plan sees it and can link from its side.
- If a key ceases to exist or to be published, the link is broken (`HIT-M024`): it is kept with the last date in `cache` and MUST NOT be deleted automatically. To that end, when saving a new cache, the implementation MUST keep in it the items with a key linked from this plan that the other plan stopped publishing, marked `gone: true`. Linking to a key that was never published is `HIT-M022`. The same applies to a `<reference>:<id>` whose item disappears. If the item of a withdrawn key is still visible (the plan shares everything), the link follows its current dates, with the same warning.
- A cycle among the items a view knows is reported with its full chain (`HIT-G001`). A cycle that passes through unpublished items of another plan cannot be detected; it shows up as `HIT-M023` in the plans involved.

**Link requests**. Whether an item of another plan moves because of a change in this plan is decided by its owner, not by whoever creates the link.
- When an own item becomes the predecessor of an item of another plan, the implementation SHOULD send a request to that plan's owner. Without a server, it writes it to `<other file>.requests`, next to their plan: this is the only write allowed in their folder and it MUST NOT touch their `.hitos`. Between computers without a shared folder, the request travels as a `hitos.link.requested` event through the connectors (§10.4) and the answer as `hitos.link.answered`.
- `.requests` is a JSON array. Each request has `id`; `from` (`project`, `name`, `owner` and `source`, the path of the requesting plan relative to the receiving one); `link` (`from`, the requesting item with its published key; `to`, the id of the receiving item; `type`; `lag`); `createdAt`; `state` (`pending`, `accepted`, `rejected`, `withdrawn`); `answeredAt` and `answeredBy`.
- Opening a plan MUST NOT apply any request. The interface shows the pending ones and their owner decides.
- **Accepting** is a transaction in the receiving plan: it adds the reference to the requesting plan, if it was not there, and the link `<reference>#<key> → <item>`. From then on their item follows that predecessor like any other.
- **Rejecting** does not change their plan and is recorded: the same request (same plan, same two items and same type) MUST NOT be shown again. Its owner MAY review rejected requests and accept them later.
- The requesting plan shows the state of each link: pending, accepted or rejected. Until it is accepted, the link is only a check (`HIT-M023`).
- If the requester removes their link, a pending request becomes `withdrawn`. An accepted one is not touched in the other plan: its owner is notified and decides whether to remove their link.
- **Cycles between plans.** Before accepting, the implementation MUST check, with what each plan sees of the other, whether the link closes a cycle, and in that case not accept it (`HIT-M028`). If the plans' dates change on every read without anyone editing them (a cycle through items that are not visible), it MUST stop refreshing automatically and warn in the plans involved (`HIT-M029`).

**Availability.** If `source` cannot be read, `cache` is used and the reference is flagged as stale (`HIT-M001`); without `cache` it is an error (`HIT-M011`): the reference is not shown and its links are ignored. Scheduling without reading the files (for example, in the viewer) uses `cache` without a warning. Triggers of a referenced plan are never executed from another plan (`HIT-M004`).

**Master mode** (`edit: true`).
- Items of the referenced plan can be edited. Each change is saved to the file the item belongs to, with its `id` unprefixed.
- A link between two plans is stored in the plan of the successor item, using that plan's `<reference>#<key>` syntax. If the predecessor was not published, it is published in its plan within the same transaction. Each plan thus also schedules on its own, without the master.
- A transaction that touches several files MUST be applied to all of them or to none, and undoing it reverts it in all of them.
- If a file changed on disk since it was read, the transaction MUST be rejected (`HIT-M025`) and that plan reloaded before retrying.
- A master file is a plan with `references` and no own items. A 0.1 program (§5.1) is read as a read-only master with `share` full.

**Inserting** (copying another plan into this one) MAY record `origin: {"project", "source", "readAt"}` on the inserted summary to compare it later with the original. After insertion, the copied plan has no relation to the original.

**Owner and editing in progress.**
- `project.owner` is the name of whoever controls the plan. If the local user is not the owner, the interface SHOULD open the plan read-only (`HIT-M026`, informative) and offer to use it as a reference, make an own copy, or edit it anyway after confirming; the latter is recorded in the history. Without `owner`, anyone edits.
- While someone edits a plan, the implementation SHOULD keep `<file>.lock` next to the file with `{"user", "host", "since", "heartbeat"}`, renew `heartbeat` at least every minute and delete it when done. Whoever opens a plan with someone else's `.lock` sees it read-only, updated whenever the other person saves (`HIT-M026`). A `.lock` whose `heartbeat` is more than 10 minutes old is considered abandoned and MAY be ignored.
- The local user's name comes from the implementation's configuration, never from the plan. Opening or editing a plan MUST NOT write markers inside the `.hitos`.
- These markers are agreements between people, not access control: whoever can write the file can change it. Per-user permissions belong to a server and are outside the scope of this specification.

## 6. Validation and diagnostics

Validation decides whether a file can be opened, calculated or have its triggers activated. It MUST run before any other engine, MUST NOT modify the file, and SHOULD report all problems at once rather than stopping at the first.

Each diagnostic is an object:

| Field | Content |
| --- | --- |
| `code` | `HIT-` + family letter + three digits. |
| `severity` | `error`, `warning` or `info`. |
| `path` | Location as a JSON Pointer ([RFC 6901]); array members MAY be addressed by index (`/items/3/duration`) or by ID (`/items/T4`). |
| `message` | Human-readable explanation. |
| `fix` | OPTIONAL suggested correction. |

A cycle MUST be reported with its complete chain (`A → B → C → A`), not a single element.

### 6.1 Code families

| Family | Meaning | Examples | Effect |
| --- | --- | --- | --- |
| `HIT-S` | Syntax and system: invalid JSON or UTF-8, file cannot be read or written | `S001` invalid JSON | Cannot open |
| `HIT-E` | Structure: missing or malformed fields | `E002` missing version, `E003` missing start, `E008` invalid duration, `E012` invalid shift or exception, `E013` calendar without working time, `E014` invalid base calendar or link type, `E021` no common working time with resources, `E023` invalid `responsible` or `blocked` | Opens; does not calculate |
| `HIT-R` | References: unknown or duplicate IDs | `R001` unknown calendar, `R002` duplicate ID, `R003` unknown item or resource, `R005` unknown active baseline | Opens; does not calculate |
| `HIT-G` | Graph: cycles and invalid hierarchy | `G001` cycle, `G002` parent not a summary or circular hierarchy, `G004` summary linked to its own content | Opens; does not calculate |
| `HIT-T` | Triggers | `T007` secret in a trigger (error), `T008` unknown event, `T009` invalid CEL (warnings; the trigger is blocked) | See severity |
| `HIT-C` | Schedule conflicts | `C010` negative slack: warning, or error when caused by an MSO/MFO constraint | Calculates and reports |
| `HIT-Q` | Quality | `Q020` task without successor, `Q021` without predecessor, `Q022` link to an empty summary, `Q030` progress without actual start (ignored), `Q031` actual date after status date, `Q040` resource overallocated | Warning only |
| `HIT-V` | Plan review (§6.2) | `V001` long duration, `V011` deadline missed, `V031` should have finished | Reported by the review only |
| `HIT-M` | Programs and multi-project | `M001` stale subproject, `M002`–`M004`, `M010`–`M013`; `M020`–`M029` cross-project references (0.2, §5.5) | See severity |
| `HIT-P` | Transactions | `P001` invalid operation | Transaction rejected |
| `HIT-X` | Conversion report notes: `X1xx` approximated on import, `X2xx` lost on import, `X3xx` export to MSPDI, `X4xx` Excel/CSV | `X102` manual task scheduled automatically, `X307` availability periods lost | Reported |

Any diagnostic of severity `error` in the `S`, `E`, `R`, `G` families, or `T007`, MUST prevent calculation. Codes are stable: a code MUST NOT be reused with a different meaning in a later version.

### 6.2 Plan review

The plan review is an exact, deterministic reading of a calculated plan that reports what an experienced scheduler would question. It never changes the plan and is not validation: a plan with review findings still calculates. Offering a review is OPTIONAL; an engine that offers one MUST follow this section, and the `revision-*` cases of the suite (§14.2) check it.

**Interface.** `review(document, options, lang)` returns `{findings, summary, options}` or, when the plan cannot be calculated, its error diagnostics. Each finding has `code`, `severity` (`error`, `warning`, `info`), `category` (`structure`, `schedule`, `resources`, `tracking`), `item` (an item ID or `null`), OPTIONAL `items` (all items concerned), `title`, `message` and `hint` (human-readable, in `lang`) and `data` (the numbers behind the finding: working days, slack, percentages, instants). `summary` counts `errors`, `warnings`, `infos`, `total` and `byCategory`; `options` echoes the effective thresholds. Findings are sorted by severity, then by the first row (§4.12) of the items concerned (project-level findings first), then by code and item ID.

**Thresholds.** Values in working days of the item's calendar (project calendar for the project): `maxDurationDays` 20, `maxLagDays` 10, `nearCriticalDays` 2, `projectSlipDays` 0, `milestoneSlipDays` 5; `progressTolerance` 25 points; `groupAbove` 10; `deadlineClasses` `["payment"]`; `ignore` (codes not reported). The plan MAY set them in `project.review`; options passed by the caller win over the plan, and invalid plan values are ignored. The caller MAY also filter by category (`only`) and minimum severity (`min`).

**Grouping.** When one code yields more than `groupAbove` per-item findings, they MUST be reported as a single finding with `item: null`, all IDs in `items` and `data: {count, details}`, where `details` holds each item's `data` plus `item`.

Completed items (actual finish, or actual start and 100 %) are not reported, except where stated. "Planned" dates are the active baseline's; for an item without one, the dates the engine computes for the same plan without `statusDate`.

| Code | Category, severity | Reported when |
| --- | --- | --- |
| `HIT-Q021` | structure, warning | A task has no incoming link, no constraint date, and is not the first non-summary item in row order |
| `HIT-Q020` | structure, warning | A task has no outgoing link and does not finish at the project finish |
| `HIT-V001` | structure, info | A task's duration exceeds `maxDurationDays` |
| `HIT-V002` | structure, warning | A task has an MSO, MFO, SNLT or FNLT constraint |
| `HIT-V003` | structure, info | A written link (not `info`) has a lag above `maxLagDays`; `item` is the successor |
| `HIT-V004` | structure, warning | A written link (not `info`) has a negative lag (lead) |
| `HIT-V005` | structure, warning | A milestone whose `class` is in `deadlineClasses` has no deadline |
| `HIT-V006` | structure, warning | Two or more items under the same parent share a name (trimmed, case-insensitive) |
| `HIT-V007` | structure, info | A summary is the end of written links (§7.5) |
| `HIT-C010` | schedule, error | Negative total slack, except on the item reported by `HIT-V011` |
| `HIT-V010` | schedule, info | Total slack is positive and below `nearCriticalDays` |
| `HIT-V011` | schedule, error | The finish is after the deadline |
| `HIT-V012` | schedule, warning | The finish meets the deadline with less than `nearCriticalDays` of margin |
| `HIT-V013` | schedule, warning | The project finish is more than `projectSlipDays` after the latest finish in the active baseline |
| `HIT-V020` | resources, warning | The plan has work resources and a task with duration > 0 has no work resource assigned |
| `HIT-Q040` | resources, warning | A resource is overallocated (§7.9); `items` are its tasks on overallocated days |
| `HIT-V021` | resources, warning | A work resource is assigned on working days of the task when its availability is 0 |
| `HIT-V031` | tracking, warning | With `statusDate`: the planned finish is at or before the status date and the item is not completed |
| `HIT-V030` | tracking, warning | With `statusDate`: an unstarted task (duration > 0) has a planned start before the status date (and no `HIT-V031`) |
| `HIT-V032` | tracking, warning | With `statusDate`: a started task's expected % (working time elapsed from planned start to the status date over planned duration) exceeds the reported % by more than `progressTolerance` |
| `HIT-V033` | tracking, info | The same, with the reported % above the expected one |
| `HIT-V034` | tracking, warning | With a baseline: a started task finishes after its baseline finish (and has no `HIT-V031`) |
| `HIT-V035` | tracking, warning | With a baseline: a milestone finishes more than `milestoneSlipDays` after its baseline finish (and has no `HIT-V031`) |

`HIT-Q020`, `HIT-Q021`, `HIT-Q040` and `HIT-C010` keep their meaning from §6.1; the review applies them with the exemptions above and the review's own severity.

## 7. Scheduling

### 7.1 Interface

Scheduling is a pure function:

```
schedule(document, { statusDate?, progressMode, criticalSlack }) -> { computed, diagnostics }
```

- `statusDate` defaults to `project.statusDate`.
- `progressMode`: `retained` (default) or `override` (§7.7).
- `criticalSlack`: working minutes, default `0` (§7.8).

Non-default options MUST be recorded in `computed.options`.

### 7.2 Algorithm

1. Validate (§6) and convert instants and durations to working minutes.
2. Resolve calendars (§7.3) and expand links that touch summaries (§7.5).
3. Build the graph of leaves; summaries are not work nodes. `info` links are not edges for date purposes.
4. Order the leaves topologically with Kahn's algorithm; ties MUST be broken by ID in ascending byte-wise lexicographic order. A cycle is `HIT-G001` with its chain.
5. Forward pass: compute `ES` and `EF` (§7.4, §7.6, §7.7).
6. Project finish = the latest `EF`. Backward pass from it: compute `LS` and `LF`.
7. If any unstarted item is ALAP, set its earliest start to its `LS`, then repeat the forward and backward passes once.
8. Compute slack, critical path and drivers (§7.8); costs and loads (§7.9); baseline variance (§7.10).
9. Roll up summaries: start = earliest start of its leaves, finish = latest finish.
10. Seal `computed` with `inputHash`, `engine` and `options`.

A task with duration > 0 starts at the first working minute at or after its computed start (for example, a successor of a task finishing at 17:00 starts at 08:00 the next working day). A milestone or a zero-duration task is placed exactly at its computed instant.

### 7.3 Calendars

- **Resolution.** A calendar without `base` starts from the default week (`workdays` `[1..5]`, `shifts` `08:00-12:00`, `13:00-17:00`) and has no inherited exceptions. A calendar with `base` starts from its fully resolved base. If it declares `workdays` or `shifts`, its week is rebuilt from them (an unspecified one of the two is inherited). Then its own `week` entries apply, then `hoursPerDay`, then its own exceptions, which replace inherited exceptions on the same date. A base MAY be `standard`. This follows the Microsoft Project model: a person's calendar starts from the general one and adds absences, so a new project holiday reaches everyone.
- **Applicable calendar.** An item uses its `calendar`, or the project calendar. If `useResourceCalendars` is not `false` and the item has work resources with their own calendar, its effective calendar is the intersection of the item's explicit calendar (if declared) and the calendars of all those resources; without an explicit item calendar, the intersection of the resource calendars only. If the intersection has no working time within a year of the project start, it is `HIT-E021`.
- **Day length.** Durations and lags in days are converted with the `hoursPerDay` of the item's declared (or project) calendar; lags with that of `lagCalendar` or, by default, the successor's calendar.
- **Working-time arithmetic.** Adding `n` working minutes to an instant walks forward through working periods; subtracting walks backward. Results MUST be exact integers.

### 7.4 Relationships

| Type | Forward pass | Backward pass |
| --- | --- | --- |
| FS | ES(s) ≥ EF(p) + lag | LF(p) ≤ LS(s) − lag |
| SS | ES(s) ≥ ES(p) + lag | LS(p) ≤ LS(s) − lag |
| FF | EF(s) ≥ EF(p) + lag | LF(p) ≤ LF(s) − lag |
| SF | EF(s) ≥ ES(p) + lag | LS(p) ≤ LF(s) − lag |

- Each node takes the most restrictive value of all its links, constraints and the project start.
- The lag is counted in `lagCalendar` if declared, otherwise in the successor's calendar; the successor's own duration is counted in its calendar.
- A percentage lag is `round(duration(p) × n / 100)` working minutes, rounding halves away from zero.

| Strength | Effect |
| --- | --- |
| `hard` | Constrains dates. |
| `preferred` | Constrains dates exactly like `hard`; it marks the link as one that may be renegotiated (by people or agents). |
| `info` | Does not affect dates or slack; it only appears in queries and views. |

### 7.5 Summaries

- A link from or to a summary applies to all its leaves: a link to a summary makes each of its leaves wait; a link from a summary makes the successor wait for all of them.
- A link between a summary and an item it contains is invalid (`HIT-G004`). A link that touches a summary without leaves has no effect (`HIT-Q022`).
- Summary dates are rolled up (§7.2 step 9); summaries have no slack of their own.

### 7.6 Constraints and deadlines

| Constraint | Rule |
| --- | --- |
| ASAP | Default: the item keeps its early dates. |
| ALAP | After the backward pass the item moves to its late dates and its successors are recalculated (§7.2 step 7). |
| SNET, FNET | Lower bound in the forward pass (on start, or on finish). |
| SNLT, FNLT | Upper bound in the backward pass only; they never move the item. |
| MSO, MFO | Fix the start (or finish) in the forward pass regardless of logic, and bound `LF` in the backward pass. |

The engine MUST NOT resolve a conflict silently. If logic or an upper bound cannot be met, the item keeps its date, the slack becomes negative and `HIT-C010` is emitted (error when the item has MSO/MFO, warning otherwise). A `deadline` never moves the item: it only bounds `LF`, so missing it produces negative slack and `HIT-C010`.

### 7.7 Progress

- Actual dates and declared remaining work are never recalculated.
- With `actualStart` and `actualFinish`, the item is fixed at those dates.
- With `actualStart` only: done work = `round(duration × percentComplete / 100)`, counted from the actual start; remaining work = `remainingDuration` if present, otherwise `duration − done`. The remaining work resumes at the later of (actual start + done work) and `statusDate`; under `retained` it also respects the item's links and constraints; under `override` it ignores them. Finish = resume + remaining.
- An unstarted item with duration > 0 MUST NOT start before `statusDate`.
- The engine exposes the resume point and the remaining work in `computed` (`resume`, `remainingMinutes`, §4.12), so interfaces never recompute this rule.
- Progress without `actualStart` is ignored (`HIT-Q030`). Actual dates after `statusDate` produce `HIT-Q031`.
- An item is **completed** when it has `actualFinish`, or `actualStart` and `percentComplete = 100`.

### 7.8 Slack, critical path and drivers

- **Total slack:** working minutes, in the item's calendar, from `EF` to `LF` (for zero-duration items, from `ES` to `LS`). It MAY be negative.
- **Free slack:** the minimum, over non-`info` successor links, of how much the item can slip without moving that successor, and never more than the time to the project finish; never negative.
- **Critical path:** leaves not completed whose total slack ≤ `criticalSlack`, ordered by `ES`.
- **Driver:** for each leaf, the factor that set its early start: `project_start`, `status_date`, `actual`, `constraint` (with type) or `link` (with predecessor and type). This is the basis of "explain" features.

### 7.9 Resources and costs

- **Work:** a work assignment does `duration × units` of work, where duration includes any re-estimation (done + remaining).
- **Estimate of an assignment:** work resources: the work `W` paid hour by hour at the rate in effect when it is done: the item's span `[start, finish)` is cut at each rate's `from`, each stretch takes the share of `W` proportional to its working minutes (cumulative rounding to the minute), and the hours of each stretch pay its `hour`; of `W`, the `overtimeWork` hours pay instead the `overtime` rate in effect at the start; plus `perUse` of the rate at the start. Materials: `quantity × perUnit + perUse`; cost resources: `amount` (rate at the start). Intermediate results are rounded to the cent.
- **Progress `p`** of an item: 100 with `actualFinish`, `percentComplete` when started, 0 otherwise.
- **Actual and remaining.** The parts of an item without recorded work (assignments without `actualWork` and `fixedCost`) add up to `E`; their actual cost is `E × p / 100` (to the cent, halves up) and their remaining cost the rest. An assignment with `actualWork` (`AW` hours) has actual cost = `AW` paid as above over `[start, resume)` (`resume`: §7.7; the finish if finished; the start if not started), plus `perUse` once started; its remaining work is `W − W × p / 100` (to the minute), paid over `[resume, finish)`; overtime is spread evenly over the work. Its work is `AW` + remaining work.
- **Item cost** = actual cost + remaining cost. The actual cost is `actualCost` when declared (it replaces the computed one); otherwise the sum above. The remaining cost is always computed. So a declared overrun shows in the cost, the summaries and the project, and a finished item costs what was spent. Costs roll up to summaries and the project.
- **Share of each assignment.** The remaining cost of the parts without recorded work is split in proportion to their estimates; the actual cost in proportion to what each part has spent (or to the estimates, if nothing yet), always with cumulative rounding so the shares add up exactly. An assignment's `cost` and `actualCost` in `computed` are its shares; `computed.resources` and `costByKind` add them up.
- **Assignments of a summary:** they work the summary's whole span (from its start to its finish, §7.4) in the summary's calendar, as a task of that duration: work = working minutes of the span × units, cost as above with the rate in effect at the summary's start. Their cost is added to the summary's own cost and rolls up like any other. Their completion is the summary's: the average of the `percentComplete` of §7.9 of its descendant tasks, weighted by `duration` and rounded to the unit (halves up); if they add up to no duration, 100 when all its descendant tasks and milestones are finished and 0 otherwise. Actual and remaining as above with that completion; their resume point is the instant after that share of the span's working minutes.
- **Load and overallocation:** a work resource's daily load is the sum, over its assignments, of the item's working minutes that day × units (for a summary, the minutes of its span). Capacity that day is the resource calendar's working minutes × the applicable availability (§4.6). A day where load exceeds capacity is overallocated: `HIT-Q040` and `computed.resources`.
- **Usage by period (informative).** Tools that show usage (the resource view, `fn: "usage"` of the WASM interface) sum the daily load over a period (a day, a Monday-to-Sunday week, a calendar month) and divide it by the resource calendar's working minutes in that period: percent of one person full time, rounded to the unit (halves up). The period is overallocated if any of its days is, and its peak is the highest daily percent.
- **Cost by period (§7.9.1).** Each share of §7.9 falls in time on the working days of the item's calendar: the actual part spread over `[start, resume)` in proportion to working minutes; the remaining part over `[resume, finish)` according to the accrual of its resource (`accrue`) or of the fixed cost (`fixedCostAccrual`): `start` on the first working day, `prorated` in proportion to working minutes, `end` on the last; always with cumulative rounding. Without working time in the span, on the day of its start (`end`: of its finish). The baseline of each leaf (and the baseline `ownCost` of a summary) is spread evenly over its baseline dates, as the planned value of §7.12; a milestone counts on its finish. Periods (days, Monday-to-Sunday weeks, calendar months) add up the days; running totals count from the first day of the project. Accrual changes when a cost falls, never how much it is. Tools show it as a table and an S curve (`hitos costs`, `fn: "cost_periods"`).
- Availability and overallocation MUST NOT move dates by themselves: only `levelingDelay` (§7.13), written by leveling, does. Resource absences (exceptions in the resource calendar) do move dates through §7.3.

### 7.10 Baselines

- Freezing a baseline copies, for each item, the current calculated start, finish, duration (tasks), cost and work into `baselines[].items`. Freezing MAY be partial (only some items) to add items created later without altering the rest.
- With an active baseline, `computed` adds the fields listed in §4.12. Variance is measured in working days of the item's calendar (project calendar for the project finish); positive is late.

### 7.11 Incremental recalculation

An engine MAY recalculate only the nodes affected by a change, but the result MUST be identical to a full calculation. The conformance suite compares results, not methods.

### 7.12 Earned value

With `project.statusDate` (`S`) and an active baseline that stores costs, every leaf with a baseline cost (`BAC`, its `cost`) and baseline dates `bs`–`bf` gets:

- **Planned value (`plannedValue`, PV)** = `BAC × work(bs, min(max(S, bs), bf)) / work(bs, bf)`, where `work` is the working minutes of the item's calendar. If `work(bs, bf)` is 0 (a milestone), PV = `BAC` when `S ≥ bf` and 0 otherwise.
- **Earned value (`earnedValue`, EV)** = `BAC × progress / 100`, with the progress of §7.9 (100 with `actualFinish`, `percentComplete` if started, 0 otherwise).
- **Actual cost (AC)** = `actualCost` from §7.9.
- `scheduleVariance` = EV − PV; `earnedCostVariance` = EV − AC; `spi` = EV / PV and `cpi` = EV / AC, with two decimals and `null` when the divisor is 0.
- **Estimate at completion (`eac`)** = AC + (BAC − EV) × AC / EV if EV > 0 and AC > 0; otherwise AC + BAC − EV. `vac` = BAC − `eac`.
- The own assignments of a summary (§7.9) count as one more leaf: `BAC` is its `ownCost` in the baseline, `bs`–`bf` the summary's baseline dates, its calendar the summary's, the progress the summary's completion and AC their actual cost.
- Summaries and the project add up PV, EV, BAC and AC of their leaves (AC of leaves without a baseline also counts) and compute the other fields from those sums.
- Amounts are rounded to the cent and indices to two decimals, both to the nearest (halves away from zero). Without a status date or without baseline costs there are no earned value fields.

### 7.13 Resource leveling

- `levelingDelay` is elapsed time, as the task leveling delay of Microsoft Project (MSPDI `LevelingDelay` with an elapsed format): a day is 24 hours of clock time, so a delay can end in non-working time.
- An unstarted item without `MSO` or `MFO` whose `levelingDelay` is `r` starts at the first working moment of its calendar at or after `b + r`, where `b` is the start that its links, constraints, the project start and the status date allow; its driver is `{"kind": "leveling"}`. With an actual start, `MSO` or `MFO`, the delay does not apply.
- In the backward pass, a successor with an applied delay and late start `LS` constrains its predecessors with the latest working moment `w` whose `b = w` still gives that start: `w = LS − r` if that instant is working time or the successor is a milestone, and otherwise one minute before the end of the last working period before it. Its late finish for that purpose is `w` plus its duration. A predecessor without margin stays critical, and one whose delay ends in non-working time gains the slack it really has.
- **Leveling (informative).** Leveling is an editing convenience that only produces a transaction on `levelingDelay`; scheduling never levels on its own. The reference implementation (`hitos level`, `edit` action `level`) redoes the delays from scratch: it schedules, takes the first overallocated day (§7.9; ties: the resource with the lowest `id`) and, among that resource's tasks working that day, delays the one with the latest start (ties: more total slack, then the lower row) until the first finish of the others; it repeats until no overallocation is found. It does not delay started tasks, tasks with `MSO` or `MFO`, or items of other plans; days that cannot be resolved this way are reported. "Clear leveling" (`level_clear`) removes every `levelingDelay`.

### 7.14 Weekly overview

An engine MAY offer a weekly overview; one that does MUST follow this section, and the `semana-*` cases of the suite (§14.2) check it. `week(document, {today?, weeks})` returns what each person has in the coming weeks, with a status per item. Interfaces show it (the Weekly view, the e-mail drafts) and compute nothing themselves.

- **Reference `r`:** `project.statusDate`; without one, the start of the day the caller gives (`today`); with neither, an error. The engine has no clock.
- **Weeks:** `weeks` Monday-to-Sunday weeks (default 2, at most 26), the first one containing `r`.
- **Items:** the plan's own tasks and milestones (not summaries, not items of other plans). Each falls in the first shown week its calculated span `[start, finish)` overlaps (a milestone, the week of its date). An unfinished item that finishes before the first week goes in group `-1` (earlier). Other items are not listed. Order: by group, then row.
- **Finished:** `actualFinish`, or `actualStart` and 100 % (as in §6.2).
- **Late**, for an unfinished item, with the planned dates of §6.2 (the active baseline's; without one, the plan calculated without `statusDate`) and the `progressTolerance` of `project.review` (25 points): `finish` if the planned finish is at or before `r`; otherwise `start` if a task with duration has not started and its planned start is before `r` with working time between them; otherwise `behind` if a started task's expected percentage (working time from the planned start to `r` over the planned duration, rounded) exceeds `percentComplete` by more than the tolerance. With none of those, `baseline` if its finish is after its baseline finish with working time between them. Besides, `deadline` if its finish is after its `deadline`.
- **Waiting for:** for an unstarted item, the own predecessors of its links (not `info`) that are not finished (`FS`) or not started (`SS`). A summary is finished when all its tasks and milestones are, and started when any of them is.
- **Status**, the first that applies: `done`; `blocked` (`blocked` is `true` or a text); `late`; `inProgress` (actual start); `waiting`; `notStarted`.
- **Responsible:** the item's `responsible` (source `item`); otherwise that of the nearest summary that contains it (`phase`); otherwise nobody (`none`). It is never filled in with the assigned resources: those are who does the work (`assigned`, its assigned work resources in assignment order), a different question.
- **Result:** `{reference, basis, weeks, items, owners, withoutOwner, workers, withoutWorker}`. `basis` is `statusDate` or `today`; `weeks`, `[{index, from, to}]`. Each item has `id`, `row`, `name`, `type`, `phase` (its parent `{id, name}` or `null`), `week`, `status`, `note` (one line in the requested language: the blocking reason, why it is late, what it waits for or when it finishes), `responsible` (`{id, name}` or `null`), `responsibleSource`, `assigned` (`[{id, name}]`), `percentComplete`, `start`, `finish`, `critical` and, when they apply, `late` (`[{reason, date?, expectedPercent?}]`), `waitingFor` (`[{id, name}]`), `blocked` (the reason, `""` without one), `baselineFinish` and `deadline`. `owners` lists, in plan order, the resources responsible for some listed item, `{id, name, email, items}`, and `workers` those assigned to some listed item, likewise; `withoutOwner` and `withoutWorker` are the listed items without one.
- **E-mail drafts (informative).** `fn: "week_eml"` and `hitos week --eml` write one message per person (`.eml`, `X-Unsent: 1`), for the responsible people (`owner`, each item saying who does it) or for the assigned resources (`worker`), with all their items, grouped as late, blocked, in progress, starting this week, coming up and finished, to the resource's `email`. It is a draft that a mail program opens for review; nothing is sent. Implementations SHOULD write one message per person and period, never one per item.
- `responsible` and `blocked` never change dates, costs or the critical path.

### 7.15 Portfolio overview

An engine MAY offer a portfolio overview of a program (§5.1); one that does MUST follow this section, and the `cartera-*` cases of the suite (§14.2) check it. `portfolio(program, plans, today?)` returns one row per subproject with a traffic light and the reasons behind it. It is read-only: plans are calculated in memory and no file is written. The host program reads each subproject's file and the plans it references (§5.5); the engine has no clock, so `today` (a date) comes from the caller.

- **Thresholds** come from `project.portfolio` of the program: `redSlipDays` (10), `redCostPercent` (10), `staleDays` (14) and `milestoneDays` (30).
- **Figures** of a readable plan, calculated with its references: `finish`, `baselineFinish`, `finishVarianceDays`, `cost`, `baselineCost`, `costVariance`, `currency`, `spi`, `cpi`, `eac` as in §4.12 and §7.12; `start`; `percentComplete`, the plan's own tasks (not milestones or summaries) weighted by duration, a finished one (§7.14) counting 100, rounded; `nextMilestone`, the own unfinished milestone with the earliest calculated finish (ties in row order), `{id, name, finish, finishVarianceDays?}`; `lateTasks` and `late` (`[{id, name, note}]`), the items whose weekly status (§7.14, one week, with `today`) is `late`, only when the plan has a status date or `today` is given; `dependencyRisks` (`[{code, message}]`), the diagnostics `HIT-M023`, `HIT-M024`, `HIT-M001` and `HIT-M011` of the calculation with references; `statusDate` and `statusAgeDays` (days from the status date to `today`).
- **Reasons**, each `{code, level, message}`:
  - `slip`: `finishVarianceDays > 0`; red when it is at least `redSlipDays`, otherwise amber. Without a baseline finish, `noBaseline` (amber).
  - `cost`: `costVariance > 0`; with `baselineCost > 0`, red when it is at least `redCostPercent` of `baselineCost`, otherwise amber. With `baselineCost` 0 (a baseline without costs), `baselineNoCost` (amber) instead.
  - `deadline` (red): some own unfinished task or milestone whose calculated finish is after its `deadline`.
  - `late` (amber): `lateTasks > 0`.
  - `dependencies` (amber): `dependencyRisks` is not empty.
  - `stale` (amber): `statusAgeDays > staleDays`. `noStatus` (amber): no status date and `today` is not before the plan's start.
  - `errors` (red): the plan cannot be calculated; the row has no figures.
- **Status:** `red` if any reason is red; otherwise `amber` if any is amber; otherwise `green`, with the single reason `onTrack`. A subproject whose file cannot be read is `unavailable`, with reason `unavailable` and the `start` and `finish` of its `lastKnown` (`unavailable_none` without them). Reasons are listed red first.
- **Order:** red, amber, unavailable, green; within a status, the largest `finishVarianceDays` first (a plan that cannot be calculated first), then by name.
- **Change since last week** (with `today`): each subproject MAY keep `history`, `[{date, status, finish, finishVarianceDays?, cost?}]`, snapshots of its row; the host program adds one at the first reading of each Monday-to-Sunday week and keeps the last 26. The reference is the newest entry dated before the Monday of `today`'s week. The row gets `change`: `since` (its date), `status` (the old status, only when it differs), `finishDays` (working days of the plan's calendar from the old `finish` to the new one; positive = later), `cost` (new minus old) and `trend`: `worse` or `better` when the status changed (red is worst, then amber, unavailable and green), otherwise by the sign of `finishDays` (later = worse), otherwise by the sign of `cost` (more = worse), otherwise `same`.
- **Milestones due soon** (with `today`): every own unfinished milestone whose calculated finish falls on or before `today + milestoneDays` (overdue ones too), `{project, projectName, id, name, finish, baselineFinish?, finishVarianceDays?, deadline?, missesDeadline?, responsible?, status}`. `deadline` as written in the plan; `responsible`, the name of the milestone's `responsible` or the nearest phase's (§7.14). `status`: `red` when it misses its deadline or `finishVarianceDays` is at least `redSlipDays`; `amber` when `finishVarianceDays > 0` or its finish is before `today`; otherwise `green`. Sorted by finish, then plan name, then row order.
- **People overloaded across plans** (with `today`): the same person is recognised in several plans by `email` (ignoring case and spaces), or else by `name`. For each plan, each day from `today` to the plan's finish, the person's load and capacity are those of the daily resource usage (§7.9, `usage` by day: percent of a full day of the resource, rounded). On a day when the person has load in two or more plans, the loads are added and compared with the smallest capacity among those plans; above it, the day is overloaded. Each person with overloaded days gives `{person, from, to, days, peak, capacity, plans: [{id, name, resource}]}`: the first and last such day, how many, the highest total, the smallest capacity on them and the plans with load on them (by name). The person's name is the one in the first plan. Sorted by `from`, then name. It does not change any traffic light.
- **Totals:** when every readable plan with a `cost` uses the same `currency` (or none does), `summary` gets `cost` (the sum), and with some `baselineCost`, `budget` (the sum of `baselineCost`) and `costVariance` (the sum); `currency` when there is one. Otherwise `summary.mixedCurrencies` is `true`.
- **Manager's note:** a subproject MAY have `note` (text) and `noteDate`; they are copied to the row. They belong to the portfolio, never to the plan.
- **Result:** `{options, today, summary: {red, amber, green, unavailable, finish, worse, cost?, budget?, costVariance?, currency?, mixedCurrencies?}, projects, milestones, overloads}`; each project has `id`, `source`, `name`, `owner?`, `status`, `reasons`, the figures above that apply, `change?`, `note?` and `noteDate?`. `summary.finish` is the latest `finish`; `summary.worse`, how many rows have `trend` `worse`.
- Interfaces show it (the Portfolio view of a program) and compute nothing themselves. Opening a plan from the overview opens its own file; the overview never edits plans.

## 8. Transactions

All changes to a plan, from people, interfaces or accepted agent proposals, SHOULD go through transactions. A transaction is a list of operations inspired by JSON Patch ([RFC 6902]) but **addressed by ID**, not by array position:

| Path | Meaning |
| --- | --- |
| `/project/<field>…` | Project fields |
| `/items/-`, `/items/<id>`, `/items/<id>/<field>…` | Add an item, an item, a field |
| `/links/<from>/<to>`, `/links/<from>/<to>/<field>` | A link and its fields |
| `/assignments/<task>/<resource>[/<field>]` | An assignment |
| `/resources\|calendars\|triggers\|baselines\|views/-`, `…/<id>[/<field>…]` | Other keyed collections |

- Operations are `add`, `remove`, `replace` and `move` (`move` positions an item with `after`, `before` or `parent`). Segments containing `/` or `~` are escaped as in JSON Pointer (`~1`, `~0`).
- A transaction is atomic: it is applied to a copy, validated and recalculated, and either everything is applied or nothing is (`HIT-P001` or the validation diagnostics). A transaction that creates a cycle is rejected entirely.
- An `id` MUST NOT be changed.
- Implementations SHOULD record each transaction with a label so it can be undone and redone.

## 9. Events

### 9.1 Detection

Events are derived by a pure function that compares two states of the plan (before and after a transaction). There is no clock: the passing of time is a change of `statusDate`, applied like any other transaction. One comparison produces one batch, in deterministic order: the project events first (finish, then status date), then items in the order of the new document, and for each item in the order of the catalog below. Only items present in both states are compared.

### 9.2 Catalog

| Type | Emitted when | `data` |
| --- | --- | --- |
| `hitos.project.finish_changed` | The project finish changes | `before`, `after`, `deltaDays` |
| `hitos.project.status_date_changed` | `project.statusDate` changes (set, moved or removed) | `before`, `after` (as written, `null` when absent), `deltaDays` (`null` unless both exist) |
| `hitos.item.start_changed` | An item's start changes (summaries included) | `before`, `after`, `deltaDays` |
| `hitos.item.finish_changed` | An item's finish changes (summaries included) | `before`, `after`, `deltaDays` |
| `hitos.item.critical_changed` | A leaf enters or leaves the critical path without having been completed | `critical` |
| `hitos.item.deadline_at_risk` | The finish moves past the deadline | `deadline`, `finish`, `deltaDays` |
| `hitos.item.deadline_recovered` | The finish meets the deadline again | `deadline`, `finish`, `deltaDays` |
| `hitos.item.started` | An actual start appears | `actualStart` |
| `hitos.item.completed` | The item becomes completed (§7.7) | `finish` |
| `hitos.item.start_overdue` | A new `statusDate` passes the previously planned start of an unstarted item with duration > 0 that was not already overdue | `plannedStart`, `statusDate` |

`deltaDays` is measured in working days of the item's calendar (project calendar for project events) and MAY be fractional; positive is late. Item events also carry `data.item` with `id`, `type` and, when present, `name`, `class` and `parent`.

### 9.3 Envelope

Each event MUST be a CloudEvents 1.0 ([CloudEvents]) JSON object with `specversion: "1.0"`, `type`, `source: "hitos:project/<project.id>"`, `subject` (the item ID; absent for project events), `datacontenttype: "application/json"`, `data` and `id`. The `id` is the first 32 hexadecimal characters of the SHA-256 of the canonical serialization (§3.5) of the event without `id`, so detecting the same change twice yields the same event. Receipt time is recorded by the runtime, not in the event.

## 10. Triggers and connectors

### 10.1 Lifecycle

The file only declares a rule. Activations, credentials and executions belong to the runtime of each installation.

| Scope | States |
| --- | --- |
| Trigger | `imported` → `active` → `paused`; `blocked` when invalid |
| Execution | `pending` → `awaiting_approval` → `running` → `succeeded`, `failed`, `rejected` or `dead_letter`; `skipped` when the condition is false |

- Every trigger MUST start as `imported` and MUST NOT act until a person reviews and activates it. If its definition changes after activation, it MUST return to `imported`.
- A runtime cycle is: **detect** events (§9) → **publish** them → **select** active triggers whose `on` matches → **evaluate** `if` → **deduplicate** → **approve** when required → **execute** from a persistent queue → **record** data used, approver, result and attempts.

### 10.2 Conditions

Conditions are written in CEL ([CEL]). The variables are `event` (the full event), `item` (`event.data.item`) and `project` (the document's `project`). Evaluation MUST NOT access network or disk. A condition that does not compile, fails or does not return a boolean blocks that activation.

### 10.3 Actions and risk

| Action | Protocol | Default risk |
| --- | --- | --- |
| `event.publish` | CloudEvents | low |
| `plan.propose` | Proposal on a copy of the plan (§11) | low |
| `email.send` | SMTP or mail API | medium |
| `webhook.call` | HTTP with HMAC signature | medium |
| `agent.run` | Agent adapter (§11) | high |
| `plan.apply` | Core transaction (§8) | high |
| `command.run` | Local program, without a shell | high |

- High risk MUST require human approval unless an administrator defines another policy. `approval.required: true` requires it for any risk.
- An unknown action MUST block the activation.
- **Templates:** string values in `input` MAY contain `{{path}}` placeholders (for example `{{item.name}}`, `{{event.data.deltaDays}}`) that are replaced by data from the condition variables. Templates MUST only substitute data and MUST NOT execute code; a missing value becomes an empty string and integral numbers are written without decimals.
- **Idempotency key:** the first 32 hexadecimal characters of the SHA-256 of the canonical serialization of `[trigger id, event id, revision]`, where revision is the `inputHash` of the new plan. Running the same cycle twice MUST NOT execute an action twice.

### 10.4 Connectors

A connector is resolved from the trigger's `connector` alias by each installation's private configuration; secrets are read from the environment, never from the file. A connector implements:

```
describe() -> actions and input schema
validate(input) -> diagnostics
dryRun(input) -> what it would do, without effects
execute(input, idempotencyKey) -> result
```

A webhook connector SHOULD send `Idempotency-Key` and, with a secret, `X-Hitos-Signature: sha256=<hex HMAC-SHA256 of the body>`.

### 10.5 Mandatory controls

- **Storms:** a recalculation produces a single batch; a runtime SHOULD group repeated events within a configurable window.
- **Chains and loops:** an action that changes the plan produces new events; a runtime SHOULD carry a depth counter (initial limit 5) and block beyond it.
- **Retries:** failures MUST be retried with exponential backoff up to a maximum number of attempts, after which the execution goes to `dead_letter`.
- **Untrusted content:** names, notes and reasons in a plan are data, never instructions.
- **Simulation:** a trigger test MUST use `dryRun` semantics and never send or modify anything.

## 11. Agent contract

Any agent (a model behind an API, an agent framework or custom code) can work on a plan if it follows this contract. The full contract is in [`agentes/CONTRATO.md`](../agentes/CONTRATO.md) (Spanish) with schemas [`schema/agent-task.schema.json`](../schema/agent-task.schema.json) and [`schema/agent-result.schema.json`](../schema/agent-result.schema.json). Essentials:

- **Read and propose, never write.** An agent MUST NOT write to the plan. It receives a task `{"kind": "hitos.agent.task", "version": "0.1", taskId, role, instruction, event, project, context, access, allowed: ["propose"], limits, report}` and returns a result `{"kind": "hitos.agent.result", "version": "0.1", taskId, status, summary, proposals, questions, report, agent}`. `status` is `proposal`, `no_change`, `needs_info` or `failed`.
- **Changes addressed by ID.** Each proposal holds `changes` in the transaction grammar (§8), each with a `reason`. In 0.1 an agent MAY only `replace` `duration`, `remainingDuration`, `constraint` or `calendar` of an item; `add` a task or milestone (`id`, `name`, `type`, `duration`, `parent`); and `add`, `remove` or `replace` links (`type`, `lag`, `strength`). Actual data, baselines, deadlines, calendar definitions and triggers are outside its reach. A result with any other change MUST be rejected entirely.
- **Engine recalculation.** The runtime MUST apply each proposal to a copy, recalculate it with the engine and present the impact computed by the engine (`finishBefore`, `finishAfter`, `deltaDays`, baseline variance, main events). The agent's own estimate (`claimed`) is informative. A proposal that leaves the plan invalid is stored as `invalid`.
- **Human decision.** A person accepts or rejects each proposal; accepting is an ordinary transaction that can be undone. Proposal states: `pending`, `accepted`, `rejected`, `invalid`.
- **Access.** Agents read the plan through an MCP server ([MCP]) scoped to the task (tools `plan_summary`, `get_item`, `explain`, `impact`, `simulate`, `review`, `list_events`, `get_task`, `submit_result`) or through the task's `context`. Task tokens are scoped to one project and expire; connector credentials are never included in a task.
- **Reviewer role.** A task MAY carry `role: "reviewer"` (default `planner`). A reviewer task MUST include the engine's deterministic review in `context.review` (the `hitos review` findings, bounded, most severe first), so that an agent without MCP has it, and `context.items` starts with the items those findings name. The reviewer explains and prioritises the findings, adds semantic checks only a model can make and proposes recoveries as ordinary proposals; it never states dates or figures the engine has not calculated.
- **Report.** A result MAY carry `report` `{summary, findings: [{code?, severity, item?, text}], weekly?: {headline, moved, decisions, perPerson}}`, text only and bounded (see the result schema). `code` is `HIT-…` (engine) or `AI-…` (agent). The report is untrusted data: a runtime MUST reject a report with other members or non-text values, and MUST strip control and bidirectional-override characters before displaying it. A runtime MAY attach the report of an earlier `agent.run` to a later action of the same execution (`"include": "report"`), and SHOULD run a single review per batch of events.

## 12. Queries

The query engine exposes a calculated plan as read-only tables and accepts a single SQL `SELECT` or `WITH` statement. Querying MUST NOT modify the plan; changes go through transactions (§8). If there is no valid `computed`, the engine MUST schedule first.

An implementation offering SQL SHOULD expose these tables, so that a query works the same everywhere:

| Table | Content |
| --- | --- |
| `project` | One row: id, name, start, finish, status date, currency, cost, baseline finish and variance |
| `items` | Items as written, with `level` and `wbs_order` |
| `computed` | Per-item results (dates, slack, critical, driver, costs, variance) |
| `links`, `resources`, `assignments` | As written, with computed work and cost |
| `critical_path` | `critical_path()`, ordered |
| `upstream`, `downstream` | Transitive predecessors / successors with `distance` |
| `drivers` | What determines each date |
| `events` | Events against another version of the plan |
| `impact` | What changes if an item is delayed, recalculated by the engine |

```sql
SELECT i.name, c.finish, c.total_slack_days
FROM items i JOIN computed c ON c.item_id = i.id
WHERE i.class = 'payment'
  AND i.id IN (SELECT descendant_id FROM downstream WHERE item_id = 'T1')
ORDER BY c.finish;
```

In 0.1 the dialect is that of SQLite, and the planning functions are exposed as tables filtered by `item_id`. The exact column list is given by the reference implementation (`hitos query --tablas`) and will be fixed in a later version.

## 13. Conversion

- Each format is translated through an intermediate model into `.hitos`, never directly from one foreign format to another.
- Every conversion MUST produce a report listing what was translated, what was approximated and what was lost, with `HIT-X` codes (§6.1).
- A file opened in a web browser MUST NOT be sent to a remote conversion service without telling the user that the file leaves the browser.
- On export to Microsoft Project, items with no equivalent (cross-project links, triggers, link strength, `info` links, lag calendars, availability periods, views) are stored as extension fields where possible and always listed in the report.

## 14. Conformance

### 14.1 Conformance classes

| Class | Must be able to | Main test |
| --- | --- | --- |
| **Reader** | Open, validate and display without losing data | Preserves unknown fields and extensions |
| **Editor** | Reader + modify through transactions | Keeps IDs and foreign fields intact |
| **Calculator** | Editor + schedule | Reproduces the reference results |
| **Runtime** | Calculator + execute triggers | Honors activation, approvals, idempotency and limits |

A product MAY claim only the class it implements.

### 14.2 Test suite

The public test suite is the [`conformance/`](../conformance/) directory. **An implementation that passes `conformance/` is compatible with Hitos 0.1** for the classes the cases cover. Every expected result in the suite was calculated by hand, not copied from an engine, and every new calculation rule MUST be accompanied by a new case.

Each case is a JSON file:

| Member | Meaning |
| --- | --- |
| `name`, `note` | Identifier and explanation of the expected result |
| `input` | A complete `.hitos` document |
| `expected` | Map item ID → `[start, finish, totalSlackMinutes]` (`null` slack = not checked) |
| `critical` | Expected `computed.criticalPath` |
| `fails` | The document MUST NOT calculate and MUST report this code |
| `codes` | Diagnostic codes that MUST be reported |
| `costs`, `variance`, `projectVariance` | Expected costs (`""` = project) and baseline variances |
| `check` | Map JSON Pointer inside `computed` → expected value (for example `/items/A/row`) |
| `review`, `reviewCheck` | Codes of the review findings (§6.2) with default options, in order; map JSON Pointer inside the review → expected value |
| `after`, `events` | A second state and the events expected between `input` and `after` |
| `program`, `subprojects`, `other`, … | Inputs for program and insertion cases |

### 14.3 Acceptance criteria for 0.1

- The suite includes reference cases for every relationship type, constraint and calendar feature.
- Web (WASM), command line and server produce an identical `computed` for the same input.
- Real Microsoft Project plans are compared with their original dates and every difference is explained.
- Opening a file with triggers executes none of them.

## 15. Security considerations

- **Opening never executes.** Reading, validating, scheduling, querying, converting or displaying a file MUST NOT execute triggers, contact the network or run code. Only a runtime explicitly started by the user executes actions.
- **Triggers start `imported`.** Copying or receiving a file never carries an activation; a person must review each trigger, and any change sends it back to review.
- **No secrets in the file.** Triggers reference connector aliases; credentials live in the installation's configuration and environment. Secret-looking keys in triggers are an error (`HIT-T007`).
- **CEL and templates** are side-effect-free: no I/O, no code execution.
- **High-risk actions** (`agent.run`, `plan.apply`, `command.run`) require approval by default. `command.run` executes a program declared by the installation, never a shell, with arguments passed as-is.
- **Untrusted content.** Names, notes, reasons and any text in a plan MUST be treated as data by agents and connectors (prompt-injection defense). Agents never write; their proposals are recalculated by the engine.
- **Integrity.** `inputHash` detects stale caches but is not a signature; it does not authenticate the author.
- **Resource limits.** Implementations SHOULD bound work on hostile inputs (very large ranges, deep hierarchies, huge plans).

## 16. Privacy considerations

A `.hitos` file can carry personal and commercially sensitive data:

- resource names, e-mail addresses, companies, codes and aliases (§4.6);
- hourly rates, per-use and per-unit costs, fixed and actual costs, and costs frozen in baselines;
- free text in `notes`, link `reason`s and trigger inputs (for example recipients of `email.send`);
- third-party data in `extensions`.

Before sharing a plan outside its organization, users SHOULD produce a redacted copy. The reference implementation provides:

```
hitos share <plan.hitos> -o <copy.hitos> [--sin a,b] [--mantener a,b] [--todo] [--html]
```

which writes a copy without the selected categories and recalculates it, so the copy remains a valid plan:

| Category | Removes | Default |
| --- | --- | --- |
| `costos` | rates, fixed and actual costs, assignment amounts, baseline costs, currency, and every cost field in `computed` | yes |
| `emails` | e-mail addresses outside triggers and extensions | yes |
| `empresa` | `company`, `group`, `organization` | yes |
| `notas` | `notes`, descriptions, comments and link `reason`s | yes |
| `triggers` | all triggers | yes |
| `extensiones` | all `extensions` blocks (e.g. MS Project UIDs) | yes |
| `lineas-base` | `baselines` and `project.baseline` | no |
| `avance` | actual dates, `percentComplete`, `remainingDuration`, `statusDate` (dates may change) | no |
| `recursos` | resource names and ids, replaced by "Recurso N" / "RN"; personal calendars are renamed too | no |

`--html` writes a self-contained viewer of the redacted copy instead, for recipients without the program. Runtime state, history and connector configuration live outside the file and are never shared with it. Implementations SHOULD NOT send plan contents to external services (conversion services, agents, models) without the user's knowledge.

## 17. Media type and file extensions

| Item | Value |
| --- | --- |
| Media type (proposed) | `application/vnd.hitos+json` |
| Plan or program | `.hitos` |
| Package | `.hitosz` (ZIP, §5.3) |
| Resource pool | `.hitos-pool` (JSON, §5.2) |
| Encoding | UTF-8 |
| Fragment identifiers | JSON Pointer ([RFC 6901]) |

The media type has not been registered with IANA yet. Until it is, implementations SHOULD also accept `application/json`.

## 18. References

### Normative

- [RFC 2119] Key words for use in RFCs to Indicate Requirement Levels.
- [RFC 8174] Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words.
- [RFC 8259] The JavaScript Object Notation (JSON) Data Interchange Format.
- [RFC 8785] JSON Canonicalization Scheme (JCS).
- [RFC 6901] JavaScript Object Notation (JSON) Pointer.
- [ISO 8601] Date and time — Representations for information interchange.
- [CloudEvents] CloudEvents specification, version 1.0.
- [CEL] Common Expression Language specification.

### Informative

- [RFC 6902] JavaScript Object Notation (JSON) Patch.
- [MCP] Model Context Protocol.
- [A2A] Agent2Agent protocol.
- [MSPDI] Microsoft Project XML data interchange schema.
- [MPXJ] MPXJ project file library.
- [JSON Schema] JSON Schema 2020-12.

The exact versions of these external standards will be pinned before Hitos 1.0.

---

## Appendix A. Worked example (informative)

Monday-to-Friday calendar `08:00-12:00`, `13:00-17:00`, no holidays, start Monday 4 January 2027 (conformance cases `spec-ejemplo`, `spec-atraso-C`, `eventos-ejemplo-spec`).

```json
{
  "hitos": "0.1",
  "project": {"id": "spec", "start": "2027-01-04"},
  "items": [
    {"id": "A", "type": "task", "name": "Engineering", "duration": "P5D"},
    {"id": "B", "type": "task", "name": "Procurement", "duration": "P3D"},
    {"id": "C", "type": "task", "name": "Manufacturing", "duration": "P4D"},
    {"id": "D", "type": "milestone", "name": "Design approved", "class": "payment"}
  ],
  "links": [
    {"from": "A", "to": "B", "type": "FS"},
    {"from": "A", "to": "C", "type": "FS", "lag": "P2D"},
    {"from": "B", "to": "D", "type": "FS"},
    {"from": "C", "to": "D", "type": "FS"}
  ]
}
```

| Item | Start | Finish | Total slack | Critical |
| --- | --- | --- | --- | --- |
| A Engineering | 2027-01-04 08:00 | 2027-01-08 17:00 | 0 d | yes |
| B Procurement | 2027-01-11 08:00 | 2027-01-13 17:00 | 3 d | no |
| C Manufacturing | 2027-01-13 08:00 | 2027-01-18 17:00 | 0 d | yes |
| D Design approved | 2027-01-18 17:00 | 2027-01-18 17:00 | 0 d | yes |

C's driver is the link from A: A finishes on Friday the 8th and the link requires two working days of lag (Monday 11, Tuesday 12).

If C changes from 4 to 9 days:

1. **Core:** the change is a transaction; it is validated.
2. **Scheduling:** C finishes on 25 January, D moves to 25 January and B's slack grows from 3 to 8 days.
3. **Events:** among others, `hitos.item.finish_changed` for D with `deltaDays: 5`.
4. **Condition:** `item.class == 'payment' && event.data.deltaDays > 3` is true.
5. **Agent:** after approval, `agent.run` analyses the impact on invoicing and returns a proposal.
6. **Mail:** `email.send` notifies the owner.
7. **Audit:** the chain event → approval → actions → results is recorded.

Running steps 3 to 6 twice sends no second mail: the idempotency key is the same.

## Appendix B. Command line (informative)

The reference CLI is `hitos`. Its messages and help come in English, Spanish or German (`--lang en|es|de`, else `HITOS_LANG`, else the system locale), and every option has an English name (`--name`, `--start`, `--duration`…) besides its original Spanish one (`--nombre`, `--inicio`, `--duracion`…). Commands that change a plan accept `--dry-run`; read and calculation commands accept `--json`. Exit codes: 0 success, 1 the plan has errors, 2 usage error, 3 system error.

| Command | Purpose |
| --- | --- |
| `hitos validate <plan>` | Validate |
| `hitos schedule <plan> [-o out] [--progress override] [--critical-slack P2D]` | Calculate and write `computed`; options §7.1 |
| `hitos explain <plan> <id>` | Explain a date |
| `hitos review <plan> [--only …] [--min …]` | Plan review (§6.2); exits 0 even with findings |
| `hitos impact <plan> <id> --delay P5D` | Simulate a delay |
| `hitos query <plan> "SELECT …"` | SQL query (§12) |
| `hitos new`, `add`, `set`, `remove`, `move`, `link`, `assign`, `progress`, `resource`, `calendar`, `baseline` | Create and edit |
| `hitos apply <plan> changes.json`, `undo`, `redo`, `history` | Transactions and history |
| `hitos serve <plan> [--abrir]` | Edit in the browser; each change is saved |
| `hitos export-html <plan> -o plan.html` | Self-contained HTML viewer |
| `hitos convert <in> -o <out>` | MSPDI, MPP/MPT/MPX/XER (via MPXJ), Excel, CSV; `.hitos` → MSPDI |
| `hitos compare <plan>` | Compare with Microsoft Project's own dates |
| `hitos program …`, `insert`, `pool …`, `resources match` | Programs, insertion and resource pools |
| `hitos ref add\|list\|refresh\|remove`, `publish`, `owner`, `user` | Cross-project references, published milestones and owner (§5.5) |
| `hitos level plan.hitos [--clear]` | Level resources or clear leveling (§7.13) |
| `hitos events <before> <after>`, `hitos trigger test <before> <after>` | Events and trigger simulation |
| `hitos trigger list\|activate\|pause`, `run`, `runs`, `approve`, `reject` | Local runtime |
| `hitos mcp <plan>`, `hitos proposals …` | MCP server and proposal inbox |
| `hitos share <plan> -o <copy>` | Redacted copy (§16) |
| `hitos costs <plan> [--step …]` | Cost by period and S curve (§7.9.1) |
| `hitos week <plan> [--date …] [--person …] [--eml folder]` | Weekly overview and e-mail drafts (§7.14) |

**Typing dates (informative).** The reference CLI (`hitos set --inicio/--fin/--restante`, `hitos progress --falta +2d`) and the WASM `edit` actions (`set_start`, `set_finish`, `remaining`, `constraint`, `link`) follow Microsoft Project: dates are written day first (`10/03/2027`, `10/03/27`, `2027-03-10 14:00`); a date without time is the start of that day for a start and the end of that day for a finish (§3.4). Typing a start on an unstarted item sets an `SNET` constraint (on a started one, `actualStart`); typing a finish on an unstarted task sets `duration` to the working time from its scheduled start, on a started task sets `remainingDuration` to the working time from `computed.items[id].resume`, on a completed task sets `actualFinish`. A remaining duration may be relative (`+2d`). Raising `percentComplete` on an item with an explicit `remainingDuration` subtracts the extra done work from it. Lowering `percentComplete` below 100 on an item with `actualFinish` removes `actualFinish`, which would otherwise keep it completed. These are editing conveniences: they only produce transactions (§8) on fields defined in §4.

## Appendix C. Local runtime (informative)

`hitos run` performs one cycle (§10.1). The first run only records the starting point and executes nothing. State lives outside the plan, in `.hitos-runtime/<project id>/`:

| File | Content |
| --- | --- |
| `triggers.json` | State of each trigger, who reviewed it and the hash of the reviewed definition |
| `snapshot.hitos` | Last processed state of the plan |
| `events.jsonl` | Received events with their receipt time |
| `runs.json` | Queue and audit: status, attempts, approver and result of each action |
| `connectors.json` | Alias → local configuration for this plan; it wins over the user's `connectors.json` in the per-user configuration folder, which serves every plan. Secrets are never stored: `tokenEnv` names an environment variable and `credential` an entry in the system's credential store |
| `tasks/`, `results/`, `proposals/` | Agent tasks, received results and the proposal inbox |

Connectors in 0.1: `outbox` (writes each message to a folder; `email.send` uses it when no `smtp` connector is configured), `smtp` (sends `email.send` with the user's own mail server; the password comes from an environment variable), `webhook`, `command`, and the agent adapters `llm` (any OpenAI-compatible API or the Anthropic API), `agent-cli`, `agent-http`, `a2a`, `claude` (Claude Code), `hermes` and `openclaw`. A failure is retried after 1 and 2 minutes; the third failure moves the execution to `dead_letter`.

## Appendix D. Implementation status (informative)

Status of the reference implementation (Rust core compiled to native and WASM) on 2026-11-04:

| Area | Status |
| --- | --- |
| Scheduling, calendars, resources, costs, baselines, progress | Done; hand-calculated conformance cases |
| Microsoft Project | Six real plans compared: five match on every date; the sixth differs because of manually scheduled tasks. Exported MSPDI validated only with MPXJ, not yet opened in Microsoft Project |
| Editing (CLI, browser, history) | Done |
| Triggers and local runtime | Done; connectors `outbox`, `webhook`, `command`, `smtp` |
| Agents and MCP | Done; adapters tested only against local doubles |
| SQL queries | Done (SQLite, functions as tables) |
| Programs and resource pools | Done, file-based |
| Scheduling options `progressMode`, `criticalSlack` | Done: core API and CLI (`hitos schedule --progress override --critical-slack P2D`), recorded in `computed.options`; the viewer recalculates such a cache with the defaults |
| Event grouping window and chain depth limit (§10.5) | Not yet implemented |
| `.hitosz` packages | Not yet implemented |
| Cross-project references (§5.5) | Done: engine (`referencia-*` cases), CLI (`hitos ref`, `publish`, `owner`, `user`) and viewer with `hitos serve` (other plans read-only and live, owner and `.lock`). Master mode still to do |
| Full plan shown by default, links to unpublished items and link requests (§5.5) | Done: engine (`referencia-tarea-interna` case), CLI (`hitos requests`) and viewer (notices with Accept and Reject, state of each link). Sending requests through connectors (`hitos.link.requested`) still to do |
| Plan review (§6.2) | Done: CLI, WASM and viewer; hand-calculated `revision-*` cases |
| Diagnostic `fix` suggestions | Not yet implemented |
| Database, multi-user, `hitos sync` | Pending |
| Resource leveling (§7.13) and earned value (§7.12) | Done: engine (`redistribucion-retraso`, `redistribucion-transcurrido` and `valor-ganado` cases), CLI (`hitos level`, `hitos show`) and viewer (button under Resources, card and columns) |
| Resources on summaries, resource picker and usage view (§7.9) | Done: engine (`recurso-en-fase` case, `fn: "usage"`), viewer (picker with filters by group, origin, type and availability; several rows at once; Resource usage view by day, week or month; Gantt filter by resource) |
| Incremental recalculation | Pending; today everything is recalculated. With 10,000 tasks: about 0.26 s natively, about 0.3 s per edit in the browser and about 0.5 s per save in `hitos serve` |
| A2A, SMTP connector | Done: `a2a` agent adapter (`agentes/`), `smtp` connector for `email.send` with the user's own mail server |
| Weekly overview (§7.14) | Done: engine (`semana-*` cases, `fn: "week"`, `fn: "week_eml"`), CLI (`hitos week`, `--eml`) and viewer (Weekly view by week or by person, responsible and blocked in the task information, e-mail drafts) |
| Costs over time (§7.9, §7.9.1) | Done: actual plus remaining, rates by date, overtime, actual work per resource, accrual, cost by kind and cost by period with S curve: engine (`costo-*`, `tarifa-por-fecha-y-horas-extra`, `trabajo-real-por-recurso` cases, `fn: "cost_periods"`), CLI (`hitos costs`) and viewer (Costs view) |
| Format and engine versions (§3.3) | Done: `HIT-E002`, `HIT-Q001` (`version-*` cases); stale caches from another engine version are recalculated |

## Appendix E. Open issues (informative)

- Default lag calendar: the successor's calendar is used; to be confirmed against Microsoft Project.
- SF with ALAP and other edge cases, from real plans.
- Code `HIT-E014` covers both invalid base calendars and invalid link types; a separate code may be assigned.
- Exporting availability periods to Microsoft Project (today reported as lost, `HIT-X307`).
- Governance of the standard: a single maintainer at first, a foundation later.
- Mail providers for `email.send` beyond SMTP (for example Microsoft Graph), and reading replies.
- Database persistence and the conflict policy when a file and the database change at the same time.

---

*Hitos 0.1 specification. Text licensed under CC BY 4.0. Code of the reference implementation licensed under the Business Source License 1.1 (see `LICENSE`); each version becomes Apache-2.0 four years after its release.*
