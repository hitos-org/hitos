// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
// Generates a synthetic plan: node scripts/gen-plan.mjs 10000 > grande.hitos
const n = Number(process.argv[2] || 10000), items = [], links = [];
let seed = 42; const r = m => (seed = (seed * 1103515245 + 12345) & 0x7fffffff) % m;
for (let i = 0; i < n; i++) {
  const id = "T" + String(i).padStart(6, "0");
  items.push({ id, type: "task", name: "Tarea " + i, duration: `P${1 + r(10)}D` });
  if (i) { links.push({ from: "T" + String(Math.max(0, i - 1 - r(50))).padStart(6, "0"), to: id, type: ["FS","FS","FS","SS","FF"][r(5)] }); }
  if (i > 100 && r(2)) links.push({ from: "T" + String(i - 60 - r(40)).padStart(6, "0"), to: id, type: "FS" });
}
console.log(JSON.stringify({ hitos: "0.1", project: { name: "Sintético", start: "2027-01-04" }, items, links }));
