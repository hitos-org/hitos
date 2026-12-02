#!/usr/bin/env bash
# Copyright (c) 2026 Henry Rasenack <info@hitos.org>
# SPDX-License-Identifier: BUSL-1.1
# Part of Hitos. Free to use, also in businesses; selling it or products built on it
# requires a commercial license. Keep this notice. See LICENSE and NOTICE.
# Builds the public viewer site in dist/site/, for any static host:
#   index.html          the viewer with the embedded WASM engine and no plan: open a .hitos
#                       by dragging it or with ?plan=examples/x.hitos; everything runs in the browser
#   hitos.wasm          the standalone engine, for use from one's own page
#   schema/             the JSON schemas (their $id point here once the domain exists)
#   examples/           example plans and a page linking them
#   .nojekyll           GitHub Pages serves the files as is
# Does not need the CLI; only cargo (with wasm32-unknown-unknown) and node.
# Usage: bash scripts/build-site.sh [plan.hitos ...]   extra example plans, listed first
set -euo pipefail
cd "$(dirname "$0")/.."
OUT=dist/site
rustup target add wasm32-unknown-unknown >/dev/null 2>&1 || true
cargo build --release -p hitos-wasm --target wasm32-unknown-unknown
rm -rf "$OUT" && mkdir -p "$OUT/schema" "$OUT/examples"
cp target/wasm32-unknown-unknown/release/hitos_wasm.wasm "$OUT/hitos.wasm"
cp schema/*.json "$OUT/schema/"
touch "$OUT/.nojekyll"

# The project's own examples (samples derived from Microsoft templates are not published).
EXAMPLES=("$@" examples/reforma-oficina.hitos muestras/programa/edificio-norte.hitos muestras/programa/edificio-sur.hitos)
cp "${EXAMPLES[@]}" "$OUT/examples/"

node - "$OUT" "${EXAMPLES[@]}" <<'NODE'
const fs = require("fs"), path = require("path");
const [out, ...examples] = process.argv.slice(2);
const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const once = (s, a, b) => {
  const i = s.indexOf(a);
  if (i < 0 || s.indexOf(a, i + 1) >= 0) throw new Error(`viewer/viewer.html: expected exactly once: ${a}`);
  return s.slice(0, i) + b + s.slice(i + a.length);
};

// The viewer: same procedure as `hitos export-html`, but without a plan.
let html = fs.readFileSync("viewer/viewer.html", "utf8");
const wasm = fs.readFileSync(path.join(out, "hitos.wasm")).toString("base64");
html = once(html, "/*HITOS_STANDALONE*/false", "true");
html = once(html, '/*HITOS_WASM*/""', JSON.stringify(wasm));
// The page loads nothing from third parties: not even fonts.
const a = html.indexOf("<!--FONTS-->"), b = html.indexOf("<!--/FONTS-->");
if (a >= 0 && b > a) html = html.slice(0, a) + html.slice(b + "<!--/FONTS-->".length);

const plans = examples.map((f) => {
  const d = JSON.parse(fs.readFileSync(f, "utf8"));
  return { file: path.basename(f), name: d.project?.name || path.basename(f), items: d.items.length,
    resources: (d.resources || []).length, triggers: (d.triggers || []).length };
});

// Opens ?plan=<same-site path> and, without a plan, offers the examples below the drag notice.
// Texts come from the viewer catalog (`T`, `site.*` keys), in the chosen language.
const loader = `<nav id="site-examples" class="site-examples" hidden>
<p data-t="site.noPlan"></p>
<ul>${plans.map((p) => `<li><a href="?plan=examples/${encodeURIComponent(p.file)}">${esc(p.name)}</a></li>`).join("")}</ul>
<p class="meta"><span data-t="site.note"></span> <a href="examples/" data-t="site.dl"></a> · <a href="schema/hitos-0.1.schema.json" data-t="site.schema"></a></p>
</nav>
<style>.site-examples{max-width:80ch;margin:0 auto 32px;padding:0 16px;text-align:center;color:var(--muted)}
.site-examples ul{list-style:none;margin:8px 0 12px;padding:0;display:flex;flex-wrap:wrap;gap:8px;justify-content:center}
.site-examples a{color:var(--accent)}.site-examples li a{display:inline-block;padding:4px 10px;border:1px solid var(--line);border-radius:6px;background:var(--panel);text-decoration:none}</style>
<script>
"use strict";
(()=>{
  const nav=document.getElementById("site-examples");
  const sync=()=>{nav.hidden=!!(typeof S!=="undefined"&&S.doc);nav.setAttribute("aria-label",T("site.examples"));for(const e of nav.querySelectorAll("[data-t]"))e.textContent=T(e.dataset.t)};
  new MutationObserver(sync).observe(document.getElementById("app"),{childList:true});
  sync();
  const p=new URLSearchParams(location.search).get("plan");
  if(!p)return;
  let url;try{url=new URL(p,location.href)}catch(e){return}
  if(url.origin!==location.origin)return fail(T("site.sameOrigin"));
  fetch(url).then(r=>{if(!r.ok)throw new Error(r.status+" "+r.statusText);return r.text()})
    .then(t=>openDoc(t,false))
    .catch(e=>fail(T("site.openFail",{p,e:e.message})));
})();
</script>`;

const head = `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="description" content="Viewer and editor for project plans in the open .hitos format. Visor y editor de planes .hitos. Viewer und Editor für Projektpläne im offenen .hitos-Format.">
<link rel="icon" href="data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M8 1l7 7-7 7-7-7z" fill="#0b6478"/></svg>')}">
</head><body>`;
fs.writeFileSync(path.join(out, "index.html"), `${head}${html}\n${loader}\n</body></html>\n`);

// Examples page.
// Examples page: English, Spanish and German, in the language chosen in the viewer (localStorage `hitos.lang`).
const EX = {
  en: { title: "Example plans", intro: 'Open them in the <a href="../">viewer</a> (calculated in your browser) or download them to use with the <code>hitos</code> CLI.', items: "{n} tasks", res: "{n} resources", trg: "{n} triggers", dl: "Download {f}", schema: "Format schema:" },
  es: { title: "Planes de ejemplo", intro: 'Ábrelos en el <a href="../">visor</a> (se calculan en tu navegador) o descárgalos para usarlos con la CLI <code>hitos</code>.', items: "{n} elementos", res: "{n} recursos", trg: "{n} triggers", dl: "Descargar {f}", schema: "Esquema del formato:" },
  de: { title: "Beispielpläne", intro: 'Öffnen Sie sie im <a href="../">Viewer</a> (Berechnung im Browser) oder laden Sie sie für die <code>hitos</code>-CLI herunter.', items: "{n} Vorgänge", res: "{n} Ressourcen", trg: "{n} Trigger", dl: "{f} herunterladen", schema: "Schema des Formats:" },
};
const rows = plans.map((p) => `<li><a class="name" href="../?plan=examples/${encodeURIComponent(p.file)}">${esc(p.name)}</a>
<span class="meta"><span data-x="items" data-n="${p.items}"></span>${p.resources ? ` · <span data-x="res" data-n="${p.resources}"></span>` : ""}${p.triggers ? ` · <span data-x="trg" data-n="${p.triggers}"></span>` : ""}</span>
<a class="dl" href="${encodeURIComponent(p.file)}" download data-x="dl" data-f="${esc(p.file)}"></a></li>`).join("\n");
fs.writeFileSync(path.join(out, "examples", "index.html"), `<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>Hitos</title>
<style>
:root{--bg:#eef1f2;--panel:#fbfcfc;--ink:#172329;--muted:#566670;--line:#d3dadd;--accent:#0b6478}
@media (prefers-color-scheme:dark){:root:not([data-theme="light"]){--bg:#11181c;--panel:#182126;--ink:#e6edf0;--muted:#9aaab2;--line:#2e3b42;--accent:#62bdd1;color-scheme:dark}}
:root[data-theme="dark"]{--bg:#11181c;--panel:#182126;--ink:#e6edf0;--muted:#9aaab2;--line:#2e3b42;--accent:#62bdd1;color-scheme:dark}
body{margin:0;background:var(--bg);color:var(--ink);font:15px/1.5 system-ui,sans-serif}
main{max-width:720px;margin:0 auto;padding:32px 16px}
a{color:var(--accent)}ul{list-style:none;padding:0}
li{background:var(--panel);border:1px solid var(--line);border-radius:8px;padding:12px 16px;margin:0 0 10px;display:grid;gap:2px}
.name{font-weight:600}.meta{color:var(--muted);font-size:13px}.dl{font-size:13px}
</style></head><body><main>
<h1 data-x="title"></h1>
<p data-x="intro"></p>
<ul>
${rows}
</ul>
<p class="meta"><span data-x="schema"></span> <a href="../schema/hitos-0.1.schema.json">hitos-0.1.schema.json</a></p>
</main>
<script>
"use strict";
(()=>{
  const EX=${JSON.stringify(EX)};
  let l="en";try{const s=localStorage.getItem("hitos.lang");if(EX[s])l=s;else for(const x of navigator.languages||[]){const b=String(x).slice(0,2).toLowerCase();if(EX[b]){l=b;break}}}catch(e){}
  const C=EX[l];document.documentElement.lang=l;document.title=C.title+" · Hitos";
  for(const e of document.querySelectorAll("[data-x]")){const v=C[e.dataset.x].replace("{n}",e.dataset.n||"").replace("{f}",e.dataset.f||"");if(e.dataset.x==="intro")e.innerHTML=v;else e.textContent=v}
})();
</script></body></html>
`);
console.log(`index.html ${(fs.statSync(path.join(out, "index.html")).size / 1e6).toFixed(2)} MB, ${plans.length} examples`);
NODE
ls -la "$OUT" "$OUT/examples" "$OUT/schema"
