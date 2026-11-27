// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
// The JSON Schema must accept every real plan in the repository and reject obvious mistakes.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync, existsSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { validator } from "./mini-jsonschema.js";

const root = fileURLToPath(new URL("../../../", import.meta.url));
const read = (f) => JSON.parse(readFileSync(join(root, f), "utf8"));
const schemaFiles = readdirSync(join(root, "schema")).filter((f) => f.endsWith(".json"));
const validate = validator(read("schema/hitos-0.1.schema.json"));

function files(dir, ext) {
  if (!existsSync(join(root, dir))) return [];
  return readdirSync(join(root, dir), { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? files(join(dir, e.name), ext) : e.name.endsWith(ext) ? [join(dir, e.name)] : []);
}

// Every document inside a conformance case: `input`, `after` and the subprojects of a program.
function caseDocs(f) {
  const c = read(f);
  const docs = [];
  const visit = (v, where) => {
    if (!v || typeof v !== "object") return;
    if (!Array.isArray(v) && "hitos" in v && Array.isArray(v.items)) return void docs.push([`${f}${where}`, v]);
    for (const [k, x] of Object.entries(v)) visit(x, `${where}/${k}`);
  };
  visit(c, "");
  return docs;
}

test("all schemas share one $id base and the $id ends with the file name", () => {
  const ids = schemaFiles.map((f) => read(join("schema", f)).$id);
  assert.ok(ids.every(Boolean), "every schema has $id");
  assert.equal(new Set(ids.map((id) => id.slice(0, id.lastIndexOf("/") + 1))).size, 1, ids.join(", "));
  schemaFiles.forEach((f, i) => assert.ok(ids[i].endsWith("/" + f), `${f}: ${ids[i]}`));
});

test("example and sample plans are valid", () => {
  const plans = [...files("examples", ".hitos"), ...files("muestras", ".hitos")];
  assert.ok(plans.length >= 3);
  for (const f of plans) assert.deepEqual(validate(read(f)), [], f);
});

test("conformance documents are valid", () => {
  const docs = files("conformance", ".json").flatMap(caseDocs);
  assert.ok(docs.length > 40);
  for (const [where, d] of docs) assert.deepEqual(validate(d), [], where);
});

test("unknown fields are accepted (the format preserves them)", () => {
  const doc = {
    hitos: "0.1",
    project: { start: "2027-01-04", "x-erp": 1 },
    items: [{ id: "A", type: "task", duration: "P1D", custom: { a: 1 } }],
    links: [{ from: "A", to: "A2", type: "FS", "x-note": true }],
    vendorData: [],
  };
  assert.deepEqual(validate(doc), []);
});

test("obvious mistakes are rejected", () => {
  const base = { hitos: "0.1", project: { start: "2027-01-04" }, items: [] };
  const bad = {
    "missing hitos": { project: base.project, items: [] },
    "task without duration": { ...base, items: [{ id: "A", type: "task" }] },
    "unknown item type": { ...base, items: [{ id: "A", type: "phase" }] },
    "unknown link type": { ...base, links: [{ from: "A", to: "B", type: "XX" }] },
    "non-ISO date": { ...base, project: { start: "04/01/2027" } },
    "items not a list": { ...base, items: {} },
  };
  for (const [what, doc] of Object.entries(bad)) assert.notDeepEqual(validate(doc), [], what);
});

for (const name of schemaFiles.filter((f) => f.startsWith("agent-"))) {
  test(`${name} is usable by a validator`, () => {
    const v = validator(read(join("schema", name)));
    assert.notDeepEqual(v({}), []);
  });
}
