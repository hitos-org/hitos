# hitos

The scheduling engine of **Hitos**, an open file format for project plans (`.hitos`), compiled to WebAssembly.
It is the same Rust engine as the `hitos` command-line tool and the browser viewer, so a plan gives the
same dates everywhere.

- Critical path (CPM) with FS/SS/FF/SF links, lags in time or percent, constraints and deadlines.
- Calendars with per-day shifts, partial and yearly exceptions, resource calendars.
- Resources, assignments, costs, overallocation, progress and baselines.
- Deterministic: integer working minutes, no clock, network or disk access inside the engine.
- No dependencies. Runs in Node 18+, browsers, Deno, Bun and workers.

## Install

```sh
npm install hitos
```

## Usage

```js
import { Hitos } from "hitos";

const hitos = await Hitos.load(); // loads the bundled hitos.wasm (about 1.8 MB)

const plan = {
  hitos: "0.1",
  project: { name: "Office move", start: "2027-01-04" },
  items: [
    { id: "A", type: "task", name: "Pack", duration: "P3D" },
    { id: "B", type: "task", name: "Move", duration: "P1D" },
    { id: "M", type: "milestone", name: "Open" },
  ],
  links: [
    { from: "A", to: "B", type: "FS" },
    { from: "B", to: "M", type: "FS" },
  ],
};

const r = hitos.schedule(plan);
if (!r.ok) throw new Error(r.diagnostics.map((d) => `${d.code} ${d.message}`).join("\n"));
console.log(r.document.computed.finish);       // "2027-01-07T17:00"
console.log(r.document.computed.criticalPath); // ["A", "B", "M"]
console.log(r.document.computed.items.B);      // start, finish, slack, driver...
```

Every call returns `{ ok: true, ... }` or `{ ok: false, diagnostics }`. A diagnostic has a stable `code`
(`HIT-...`), a `severity`, a JSON `path` and a `message` in the engine language (match on `code`, which never changes). Methods accept the document as an object or as a
JSON string, never modify it, and keep every field they do not understand.

### Language

Messages, notes, reports and default names come in English unless you choose another language:
`"en"`, `"es"` or `"de"` (also tags like `"en-US"`, which reads `03/10/2027` as March 10, or `"de-DE"`).

```js
const hitos = await Hitos.load(undefined, { lang: "de" });
hitos.lang = "es";                                         // change it later
hitos.edit(plan, "parse_date", { text: "03/10/2027", lang: "en-US" }); // per request
```

### Read a file in Node

```js
import { readFile } from "node:fs/promises";
const doc = JSON.parse(await readFile("plan.hitos", "utf8"));
const { document } = hitos.schedule(doc);
```

### Validate

```js
const { ok, diagnostics } = hitos.validate(doc); // errors and warnings, without returning the document
```

### Review

```js
const r = hitos.review(doc, { min: "warning" });
for (const f of r.findings) console.log(f.severity, f.code, f.item, f.message, "→", f.hint);
// f.data holds the numbers: {"totalSlackDays": -3}, {"expectedPercent": 60, "percentComplete": 10}, ...
```

Exact, deterministic checks grouped in four categories: structure (missing predecessors or successors, long
durations, hard constraints, long lags and leads, payment milestones without deadline, duplicate names, links on
summary tasks), schedule (negative slack, near-critical tasks, deadlines missed or at risk, finish later than the
baseline), resources (tasks without resources, overallocation, assignments while unavailable) and tracking
(with a status date: should have started or finished, % complete behind or ahead; with a baseline: slipping tasks
and milestones). Thresholds can be set in the plan (`project.review`) or per call.

### Change a plan: operations

`apply` runs a list of operations as one transaction and recalculates. Paths use ids, not positions.

```js
const r = hitos.apply(doc, [
  { op: "replace", path: "/items/A/duration", value: "P5D" },
  { op: "add", path: "/links/A/M", value: { type: "FS", lag: "P2D" } },
  { op: "add", path: "/items/-", value: { id: "C", type: "task", name: "Clean", duration: "PT4H" } },
]);
```

If the result is invalid (for example a cycle), nothing is applied and `ok` is `false`.

### Editing actions

`edit` turns user-level actions into operations, with the same text syntax as MS Project columns.
Pass `apply: true` to also get the recalculated document.

```js
hitos.edit(doc, "predecessors", { task: "M", text: "A FS+2d; B" });
hitos.edit(doc, "resources", { task: "A", text: "ana[50%]; concrete[12.5]" }); // ids or names from doc.resources
hitos.edit(doc, "duration", { task: "A", text: "2w" });
hitos.edit(doc, "add_item", { after: "A", type: "milestone", name: "Ready", apply: true });
hitos.edit(doc, "add_item", { before: "B", items: [{ name: "Dig" }, { name: "Pour", duration: "2d" }] }); // insert; links keep their IDs
hitos.edit(doc, "chain", { ids: ["C", "A", "B"] });  // "Link tasks": A → B → C in row order (computed.items[id].row)
hitos.edit(doc, "progress", { id: "A", pct: 60 });
hitos.edit(doc, "remaining", { id: "A", text: "+2d" });          // "we need 2 more days": finish and successors move
hitos.edit(doc, "set_start", { id: "B", text: "10/03/2027" });  // not started: SNET constraint; started: actual start
hitos.edit(doc, "set_finish", { id: "B", text: "12/03/2027" }); // duration (or remaining duration, or actual finish)
hitos.edit(doc, "constraint", { id: "B", text: "MSO 2027-03-10 14:00" });
hitos.edit(doc, "link", { from: "A", to: "B", type: "SS", lag: "-1d" }); // one link's type and lag (lead)
hitos.edit(doc, "exception", { calendar: "office", date: "2027-01-06", name: "Holiday", apply: true }); // a calendar in doc.calendars
```

Actions: `predecessors`, `resources`, `duration` (also relative: `+2d`), `indent`, `outdent`, `progress`, `update_through`,
`set_start`, `set_finish`, `remaining`, `constraint`, `link`, `parse_date` (dates are day-first: `10/03/2027`, `10/03/27`, `2027-03-10 14:00`),
`next_id`, `add_item`, `new_calendar`, `calendar_week`, `exception`, `remove_exception`, `import_ics`,
`absence`, `availability`, `chain`, `unlink`. A plain number typed as a predecessor is a row number (`computed.items[id].row`).

### Generic call

```js
hitos.call({ fn: "schedule", document: doc });
hitos.callText('{"fn":"schedule","document":{...}}'); // string in, string out
```

## Loading in browsers and bundlers

`Hitos.load()` resolves `hitos.wasm` with `new URL("./hitos.wasm", import.meta.url)`, which Vite, webpack 5,
esbuild and Parcel understand. You can also pass the file yourself:

```js
await Hitos.load("/assets/hitos.wasm");           // URL or path
await Hitos.load(await fetch(url));               // Response
await Hitos.load(bytes);                          // ArrayBuffer or Uint8Array
await Hitos.load(await WebAssembly.compile(bytes)); // compiled module
```

The engine runs synchronously. For large plans in a browser, run it in a Web Worker.

## The format

A `.hitos` file is JSON. Inputs (`project`, `calendars`, `items`, `links`, `resources`, `assignments`,
`baselines`, `triggers`, `views`) are kept apart from `computed`, a cache that the engine rewrites and seals
with `inputHash`. Opening a file never runs triggers, and the file never stores secrets.

The JSON Schema ships with the package: `hitos/schema/hitos-0.1.schema.json`. TypeScript types for the
whole document are in `index.d.ts` (`HitosDocument`, `Item`, `Link`, `Computed`, ...).

## License

Created by Henry Rasenack <info@hitos.org>. Business Source License 1.1: free to use, including in businesses; selling it or a product built on it needs a commercial license. Each version becomes Apache-2.0 four years after release. The format specification and schemas are CC BY 4.0. Provided without warranty; see LICENSE and NOTICE.
