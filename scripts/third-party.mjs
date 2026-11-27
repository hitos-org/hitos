// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
// Writes THIRD-PARTY-LICENSES.txt: every crate compiled into the hitos binary for a target,
// with its license id and the license texts it ships. Required to distribute binaries (MIT/BSD notices).
// Usage: node scripts/third-party.mjs [target-triple] [output]   (default: host target, dist/THIRD-PARTY-LICENSES.txt)
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";

const target = process.argv[2] || execFileSync("rustc", ["-vV"], { encoding: "utf8" }).match(/host: (\S+)/)[1];
const out = process.argv[3] || "dist/THIRD-PARTY-LICENSES.txt";
const meta = JSON.parse(execFileSync("cargo", ["metadata", "--format-version", "1", "--locked", "--filter-platform", target],
  { encoding: "utf8", maxBuffer: 256 << 20 }));
const pkgs = new Map(meta.packages.map((p) => [p.id, p]));
const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
const workspace = new Set(meta.workspace_members);

// Walk normal and build dependencies from the CLI and the WASM engine; dev-dependencies are not shipped.
const roots = meta.packages.filter((p) => ["hitos-cli", "hitos-wasm"].includes(p.name)).map((p) => p.id);
const seen = new Set();
const stack = [...roots];
while (stack.length) {
  const id = stack.pop();
  if (seen.has(id)) continue;
  seen.add(id);
  for (const d of nodes.get(id)?.deps ?? []) {
    if (d.dep_kinds.some((k) => k.kind !== "dev")) stack.push(d.pkg);
  }
}

const LICENSE_FILE = /^(licen[cs]e|copying|notice|copyright|unlicense)/i;
const list = [...seen].filter((id) => !workspace.has(id)).map((id) => pkgs.get(id))
  .sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));
let text = `Third-party software in Hitos (${target})\n\nHitos itself: see LICENSE and NOTICE.\n` +
  `The following ${list.length} libraries are compiled into the program, each under its own license.\n\n`;
text += list.map((p) => `- ${p.name} ${p.version}: ${p.license || p.license_file || "see below"}`).join("\n") + "\n";
for (const p of list) {
  const dir = dirname(p.manifest_path);
  const files = readdirSync(dir).filter((f) => LICENSE_FILE.test(f)).sort();
  text += `\n${"=".repeat(78)}\n${p.name} ${p.version}\nLicense: ${p.license || "-"}\n` +
    (p.repository ? `Source: ${p.repository}\n` : "") + `${"=".repeat(78)}\n`;
  for (const f of files) text += `\n--- ${f} ---\n\n${readFileSync(join(dir, f), "utf8").trim()}\n`;
  // A package that ships no license file: its text, copied from its repository, is kept in scripts/licenses/<name>.txt.
  const kept = join("scripts", "licenses", `${p.name}.txt`);
  if (!files.length && existsSync(kept)) text += `\n--- LICENSE (from ${p.repository || "its repository"}) ---\n\n${readFileSync(kept, "utf8").trim()}\n`;
  else if (!files.length) text += `\n(No license file in the package; license: ${p.license}.)\n`;
}
mkdirSync(dirname(out), { recursive: true });
writeFileSync(out, text);
console.log(`${out}: ${list.length} crates`);
