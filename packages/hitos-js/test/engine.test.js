// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
// Runs the WASM engine from Node and checks it against the native CLI (`target/release/hitos`).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, existsSync, mkdtempSync, rmSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import Hitos, { load } from "../index.js";

const root = fileURLToPath(new URL("../../../", import.meta.url));
const example = join(root, "examples", "reforma-oficina.hitos");
const cli = ["hitos.exe", "hitos"].map((n) => join(root, "target", "release", n)).find(existsSync);
const doc = JSON.parse(readFileSync(example, "utf8"));
const hitos = await Hitos.load();

test("schedule computes the example plan", () => {
  const r = hitos.schedule(doc);
  assert.equal(r.ok, true, JSON.stringify(r.diagnostics));
  assert.match(r.document.computed.inputHash, /^sha256:[0-9a-f]{64}$/);
  assert.ok(r.document.computed.criticalPath.length > 0);
  // The input is not modified and unknown fields survive.
  assert.equal(doc.computed, undefined);
  assert.deepEqual(r.document.extensions, doc.extensions);
});

test("finish date and dates match the native CLI", { skip: !cli && "target/release/hitos not built" }, () => {
  const dir = mkdtempSync(join(tmpdir(), "hitos-js-"));
  try {
    const out = join(dir, "plan.hitos");
    const info = JSON.parse(execFileSync(cli, ["schedule", example, "-o", out, "--json"], { encoding: "utf8" }));
    const native = JSON.parse(readFileSync(out, "utf8"));
    const wasm = hitos.schedule(doc).document;
    assert.equal(wasm.computed.finish, info.finish);
    assert.deepEqual(wasm.computed.criticalPath, info.criticalPath);
    assert.deepEqual(wasm.computed.items, native.computed.items);
    assert.equal(wasm.computed.inputHash, native.computed.inputHash);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("validate reports errors with codes", () => {
  assert.deepEqual(hitos.validate(doc), { ok: true, diagnostics: hitos.schedule(doc).diagnostics });
  const bad = { ...doc, links: [...doc.links, { from: "M3", to: "M0", type: "FS" }] };
  const v = hitos.validate(bad);
  assert.equal(v.ok, false);
  assert.ok(v.diagnostics.some((d) => d.severity === "error" && /^HIT-/.test(d.code)));
  assert.throws(() => hitos.validate("{"), SyntaxError);
  assert.match(hitos.callText("{"), /HIT-S001/);
});

test("messages come in the chosen language", async () => {
  const noDuration = { hitos: "0.1", project: { start: "2027-01-04" }, items: [{ id: "A", type: "task" }] };
  const text = (h) => h.validate(noDuration).diagnostics.find((d) => d.code === "HIT-E008").message;
  assert.equal(hitos.lang, "en");
  assert.equal(text(hitos), "Task A has no duration");
  const de = await Hitos.load(undefined, { lang: "de" });
  assert.equal(text(de), "Vorgang A hat keine Dauer");
  de.lang = "es";
  assert.equal(text(de), "La tarea A no tiene duración");
  // A request's own lang wins; en-US reads slashed dates month first.
  assert.equal(hitos.edit(doc, "parse_date", { text: "03/10/2027", lang: "en-US" }).value, "2027-03-10");
  assert.equal(hitos.edit(doc, "parse_date", { text: "03/10/2027" }).value, "2027-10-03");
});

test("apply runs a transaction and recalculates", () => {
  const before = hitos.schedule(doc).document.computed.finish;
  const r = hitos.apply(doc, [{ op: "replace", path: "/items/E1/duration", value: "P25D" }]);
  assert.equal(r.ok, true, JSON.stringify(r.diagnostics));
  assert.ok(r.document.computed.finish > before, `${r.document.computed.finish} > ${before}`);
  assert.equal(r.document.items.find((i) => i.id === "E1").duration, "P25D");
});

test("edit builds operations, optionally applied", () => {
  const ops = hitos.edit(doc, "duration", { text: "3d", task: "E1" });
  assert.equal(ops.ok, true);
  assert.deepEqual(ops.ops, [{ op: "replace", path: "/items/E1/duration", value: "P3D" }]);
  const next = hitos.edit(doc, "next_id", { prefix: "T" });
  assert.equal(typeof next.id, "string");
  const added = hitos.edit(doc, "add_item", { after: "E1", name: "Review", apply: true });
  assert.equal(added.ok, true, JSON.stringify(added.diagnostics));
  assert.ok(added.document.items.some((i) => i.name === "Review"));
});

test("call is the generic entry point and accepts a JSON string document", () => {
  const r = hitos.call({ fn: "schedule", document: doc });
  assert.equal(r.ok, true);
  assert.equal(hitos.schedule(JSON.stringify(doc)).document.computed.finish, r.document.computed.finish);
  assert.equal(hitos.call({ fn: "nothing" }).ok, false);
});

test("load accepts bytes, a path and a module", async () => {
  const wasmPath = fileURLToPath(new URL("../hitos.wasm", import.meta.url));
  const bytes = readFileSync(wasmPath);
  for (const src of [bytes, wasmPath, await WebAssembly.compile(bytes)]) {
    const h = await load(src);
    assert.equal(h.schedule(doc).ok, true);
  }
});

test("many calls do not leak or corrupt memory", () => {
  const finish = hitos.schedule(doc).document.computed.finish;
  for (let i = 0; i < 200; i++) assert.equal(hitos.schedule(doc).document.computed.finish, finish);
});

test("review returns the same findings as the native CLI", { skip: !cli && "target/release/hitos not built" }, () => {
  const r = hitos.review(doc, { min: "info" });
  assert.equal(r.ok, true, JSON.stringify(r.diagnostics));
  const native = JSON.parse(execFileSync(cli, ["review", example, "--json", "--lang", "en"], { encoding: "utf8" }));
  assert.deepEqual(r.findings, native.findings);
  assert.ok(r.findings.some((f) => f.code === "HIT-V005"));
  assert.equal(hitos.review(doc, { only: ["schedule"] }).findings.length, native.summary.byCategory.schedule);
  assert.equal(hitos.review(doc, { min: "nope" }).ok, false);
});
