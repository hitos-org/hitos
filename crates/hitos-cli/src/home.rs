// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! `hitos start` (and double-click on the executable): start screen in the browser to create, open,
//! import and organize plans without commands. Plans live in a folder (by default Documents/Hitos) and
//! each opens with its own `hitos serve` on another port, which returns here with "My plans".
//! Like `hitos serve`, it only listens on 127.0.0.1 and requires the session token. There is a single start
//! screen per folder: a second double-click opens the one already running.

use crate::lang::{lang, tr_in};
use crate::presence::{self, Mode};
use crate::serve::{json_reply, open_browser, respond, token};
use crate::fail;
use hitos_core::{msg, schedule_document, Lang, Msg, Options};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::path::{Path, PathBuf};
use std::process::Child;

/// Start screen ports; plans use others (chosen by the system).
const PORTS: std::ops::Range<u16> = 7300..7311;
/// Folders inside the plans folder: deleted (recoverable) and templates.
const TRASH: &str = ".papelera";
const TEMPLATES: &str = ".plantillas";

/// The Windows Documents folder, also if it is in OneDrive (known folders API).
#[cfg(windows)]
fn documents() -> Option<PathBuf> {
    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);
    const FOLDERID_DOCUMENTS: Guid = Guid(0xFDD39AD0, 0x238F, 0x46AF, [0xAD, 0xB4, 0x6C, 0x85, 0x48, 0x03, 0x69, 0xC7]);
    #[link(name = "shell32")]
    extern "system" {
        fn SHGetKnownFolderPath(id: *const Guid, flags: u32, token: *mut std::ffi::c_void, path: *mut *mut u16) -> i32;
    }
    #[link(name = "ole32")]
    extern "system" {
        fn CoTaskMemFree(p: *mut std::ffi::c_void);
    }
    let mut p: *mut u16 = std::ptr::null_mut();
    // SAFETY: the API returns a 0-terminated UTF-16 string that is freed with CoTaskMemFree.
    unsafe {
        if SHGetKnownFolderPath(&FOLDERID_DOCUMENTS, 0, std::ptr::null_mut(), &mut p) != 0 || p.is_null() {
            return None;
        }
        let mut n = 0;
        while *p.add(n) != 0 {
            n += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
        CoTaskMemFree(p as *mut std::ffi::c_void);
        Some(PathBuf::from(s))
    }
}

#[cfg(not(windows))]
fn documents() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    Some(home.join("Documents")).filter(|d| d.is_dir())
}

/// Documents/Hitos; if there is no Documents folder, Hitos in the home folder.
fn default_folder() -> PathBuf {
    if let Some(d) = documents() {
        return d.join("Hitos");
    }
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    home.join("Hitos")
}

pub(crate) fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

pub(crate) fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => match std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                Some(v) => {
                    out.push(v);
                    i += 3;
                    continue;
                }
                None => out.push(b'%'),
            },
            b'+' => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn query<'a>(path: &'a str, key: &str) -> Option<&'a str> {
    path.split_once('?')?.1.split('&').find_map(|kv| kv.strip_prefix(key)?.strip_prefix('='))
}

/// Only a `.hitos` file name in the folder: no paths.
fn plan_name(name: &str) -> Option<&str> {
    (name.ends_with(".hitos") && !name.contains(['/', '\\', ':']) && !name.starts_with('.')).then_some(name)
}

/// A free name in the folder based on the project name.
fn free_name(dir: &Path, project: &str) -> String {
    let base = hitos_core::edit::slug(project);
    let base = if base.is_empty() { "plan".to_string() } else { base };
    (1..).map(|n| if n == 1 { format!("{base}.hitos") } else { format!("{base}-{n}.hitos") }).find(|f| !dir.join(f).exists()).unwrap()
}

fn day_text(t: std::time::SystemTime) -> String {
    let secs = t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let (y, m, d) = hitos_core::calendar::civil_from_days(secs.div_euclid(86400));
    format!("{y:04}-{m:02}-{d:02}")
}

fn read_doc(p: &Path) -> Option<Value> {
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok())
}

/// What is shown of each plan in the list (the portfolio): name, dates, slippage, owner and who is editing it.
struct Info {
    file: String,
    name: String,
    changed: String,
    stamp: std::time::SystemTime,
    finish: String,
    slip: Option<f64>,
    owner: String,
    editing: String,
    /// A portfolio (§7.15): how many plans it brings together.
    portfolio: Option<usize>,
}

fn plans(dir: &Path, me: &str) -> Vec<Info> {
    let mut v: Vec<Info> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let file = e.file_name().to_string_lossy().into_owned();
            plan_name(&file)?;
            let stamp = e.metadata().ok()?.modified().ok()?;
            let doc = read_doc(&e.path()).unwrap_or(Value::Null);
            let c = &doc["computed"];
            let path = e.path().display().to_string();
            let editing = match presence::mode(&doc, &path, me, false) {
                Mode::Locked(l) => l.user,
                _ => String::new(),
            };
            // A portfolio has no dates of its own: its finish is the latest of its plans' last known ones.
            let portfolio = crate::cmd_portfolio::is_portfolio(&doc).then(|| doc["subprojects"].as_array().map_or(0, Vec::len));
            let known = doc["subprojects"].as_array().into_iter().flatten().filter_map(|s| s["lastKnown"]["finish"].as_str()).max().map(String::from);
            Some(Info {
                name: doc["project"]["name"].as_str().map(String::from).unwrap_or_else(|| file.clone()),
                changed: day_text(stamp),
                stamp,
                finish: c["finish"].as_str().map(String::from).or(known).map(|s| s.get(..10).unwrap_or(&s).to_string()).unwrap_or_default(),
                slip: c["finishVarianceDays"].as_f64(),
                owner: doc["project"]["owner"].as_str().unwrap_or("").to_string(),
                editing,
                portfolio,
                file,
            })
        })
        .collect();
    v.sort_by(|a, b| b.stamp.cmp(&a.stamp));
    v
}

/// `.hitos` files in a subfolder (deleted or templates): (file, project name).
fn sub_plans(dir: &Path, sub: &str) -> Vec<(String, String)> {
    let d = dir.join(sub);
    let mut v: Vec<(String, String)> = std::fs::read_dir(&d)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let f = e.file_name().to_string_lossy().into_owned();
            plan_name(&f)?;
            let n = read_doc(&e.path()).and_then(|x| x["project"]["name"].as_str().map(String::from)).unwrap_or_else(|| f.clone());
            Some((f, n))
        })
        .collect();
    v.sort();
    v
}

fn preset_label(p: &str) -> Msg {
    match p {
        "lun-vie-8-17" => msg!("cli.home.cal_mf_8"),
        "lun-vie-7-16" => msg!("cli.home.cal_mf_7"),
        "lun-sab-8-17" => msg!("cli.home.cal_ms_8"),
        _ => msg!("cli.home.cal_24x7"),
    }
}

fn urlenc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn page(l: Lang, dir: &Path, tok: &str, open: &BTreeMap<PathBuf, (Child, u16)>, me: &str) -> String {
    let t = |m: Msg| esc(&tr_in(l, &m));
    let list = plans(dir, me);
    let rows: String = if list.is_empty() {
        format!("<p class=\"meta\">{}</p>", t(msg!("cli.home.none")))
    } else {
        let tr: String = list
            .iter()
            .map(|p| {
                let mut badges = vec![];
                if open.contains_key(&dir.join(&p.file)) {
                    badges.push(format!("<span class=\"badge\">{}</span>", t(msg!("cli.home.is_open"))));
                }
                if let Some(n) = p.portfolio {
                    badges.push(format!("<span class=\"badge\">{}</span>", t(msg!("cli.home.pf_badge", n = n))));
                }
                if !p.editing.is_empty() {
                    badges.push(format!("<span class=\"badge warn\">{}</span>", t(msg!("cli.home.editing", user = &p.editing))));
                }
                let slip = match p.slip {
                    Some(s) if s > 0.0 => format!("<span class=\"late\">+{}</span>", t(msg!("cli.home.days", n = format!("{s}")))),
                    Some(s) if s < 0.0 => t(msg!("cli.home.days", n = format!("{s}"))),
                    Some(_) => "0".into(),
                    None => "—".into(),
                };
                let f = esc(&p.file);
                format!(
                    r#"<tr data-name="{n}" data-file="{f}" data-changed="{c}" data-finish="{fi}"><td><a href="/open?f={u}&amp;t={tok}"><b>{n}</b></a> {b}<div class="meta">{f}{own}</div></td><td>{c}</td><td>{fi}</td><td>{slip}</td><td class="acts"><button type="button" class="ghost" data-op="rename" data-f="{f}" data-n="{n}">{rn}</button><button type="button" class="ghost" data-op="duplicate" data-f="{f}">{dup}</button>{tplb}<button type="button" class="ghost" data-op="delete" data-f="{f}" data-n="{n}">{del}</button></td></tr>"#,
                    n = esc(&p.name),
                    u = esc(&urlenc(&p.file)),
                    b = badges.join(" "),
                    own = if p.owner.is_empty() { String::new() } else { format!(" · {}", t(msg!("cli.home.owner", user = &p.owner))) },
                    c = esc(&p.changed),
                    fi = esc(&p.finish),
                    rn = t(msg!("cli.home.rename")),
                    dup = t(msg!("cli.home.duplicate")),
                    // A portfolio is no template: it has no tasks to start a plan from.
                    tplb = if p.portfolio.is_some() { String::new() } else { format!(r#"<button type="button" class="ghost" data-op="template" data-f="{f}">{}</button>"#, t(msg!("cli.home.as_template"))) },
                    del = t(msg!("cli.home.delete")),
                )
            })
            .collect();
        format!(
            r#"<div class="tools"><input type="search" id="q" placeholder="{sp}" aria-label="{sp}" autocomplete="off"><label class="inl">{so}<select id="sort"><option value="changed">{s1}</option><option value="name">{s2}</option><option value="finish">{s3}</option></select></label></div>
<div class="tw"><table id="plans"><thead><tr><th>{h1}</th><th>{h2}</th><th>{h3}</th><th>{h4}</th><th><span class="sr">{h5}</span></th></tr></thead><tbody>{tr}</tbody></table></div>"#,
            sp = t(msg!("cli.home.search")),
            so = t(msg!("cli.home.sort")),
            s1 = t(msg!("cli.home.sort_changed")),
            s2 = t(msg!("cli.home.sort_name")),
            s3 = t(msg!("cli.home.sort_finish")),
            h1 = t(msg!("cli.home.col_plan")),
            h2 = t(msg!("cli.home.col_changed")),
            h3 = t(msg!("cli.home.col_finish")),
            h4 = t(msg!("cli.home.col_slip")),
            h5 = t(msg!("cli.home.col_actions")),
        )
    };
    let trash = sub_plans(dir, TRASH);
    let trash_html = if trash.is_empty() {
        String::new()
    } else {
        let li: String = trash.iter().map(|(f, n)| format!(r#"<li>{} <span class="meta">{}</span> <button type="button" class="ghost" data-op="restore" data-f="{}">{}</button></li>"#, esc(n), esc(f), esc(f), t(msg!("cli.home.restore")))).collect();
        format!("<details><summary>{}</summary><ul class=\"simple\">{li}</ul></details>", t(msg!("cli.home.trash", n = trash.len())))
    };
    let templates = sub_plans(dir, TEMPLATES);
    let tpl_html = if templates.is_empty() {
        String::new()
    } else {
        let li: String = templates.iter().map(|(f, n)| format!(r#"<li>{} <span class="meta">{}</span> <button type="button" class="ghost" data-op="untemplate" data-f="{}">{}</button></li>"#, esc(n), esc(f), esc(f), t(msg!("cli.home.delete")))).collect();
        format!("<details><summary>{}</summary><ul class=\"simple\">{li}</ul></details>", t(msg!("cli.home.templates", n = templates.len())))
    };
    let base_opts: String = templates
        .iter()
        .map(|(f, n)| format!("<option value=\"tpl:{}\">{}</option>", esc(f), t(msg!("cli.home.base_tpl", name = n))))
        .chain(list.iter().filter(|p| p.portfolio.is_none()).map(|p| format!("<option value=\"plan:{}\">{}</option>", esc(&p.file), t(msg!("cli.home.base_plan", name = &p.name)))))
        .collect();
    // New portfolio: the folder's plans to choose from.
    let pf_list: String = list
        .iter()
        .filter(|p| p.portfolio.is_none())
        .map(|p| format!(r#"<label class="chk"><input type="checkbox" name="pf" value="{}"> {} <span class="meta">{}</span></label>"#, esc(&p.file), esc(&p.name), esc(&p.file)))
        .collect();
    let pf_html = if pf_list.is_empty() {
        format!("<p class=\"meta\">{}</p>", t(msg!("cli.home.pf_no_plans")))
    } else {
        format!(
            r#"<form id="pfnew"><label>{}<input name="name" required value="{}"></label><fieldset><legend>{}</legend>{pf_list}</fieldset><button>{}</button></form>"#,
            t(msg!("cli.home.pf_name")),
            t(msg!("cli.home.pf_name_ph")),
            t(msg!("cli.home.pf_pick")),
            t(msg!("cli.home.pf_create"))
        )
    };
    let cals: String = hitos_core::edit::PRESETS.iter().map(|p| format!("<option value=\"{p}\">{}</option>", t(preset_label(p)))).collect();
    let user_card = if me.is_empty() {
        format!(
            r#"<section class="ask"><h2>{}</h2><p class="meta">{}</p><form id="user"><label>{}<input name="name" required maxlength="80" autocomplete="name"></label><button>{}</button></form></section>"#,
            t(msg!("cli.home.who_title")),
            t(msg!("cli.home.who_hint")),
            t(msg!("cli.home.who_label")),
            t(msg!("cli.home.save"))
        )
    } else {
        String::new()
    };
    let strings = json!({
        "err": tr_in(l, &msg!("cli.home.failed")), "mpp": tr_in(l, &msg!("cli.home.mpp")), "open": tr_in(l, &msg!("cli.home.open_plan")),
        "rename": tr_in(l, &msg!("cli.home.rename_ask")), "del": tr_in(l, &msg!("cli.home.delete_ask")), "user": tr_in(l, &msg!("cli.home.who_label")),
        "bye": tr_in(l, &msg!("cli.home.bye")), "quit": tr_in(l, &msg!("cli.home.quit_ask")),
        "gone": tr_in(l, &msg!("cli.home.gone")),
        "checking": tr_in(l, &msg!("cli.home.checking")), "latest": tr_in(l, &msg!("cli.upd.latest", version = "{version}")),
        "newer": tr_in(l, &msg!("cli.home.update_new", latest = "{latest}", installed = "{installed}")),
        "get": tr_in(l, &msg!("cli.home.update_get")), "notes": tr_in(l, &msg!("cli.home.update_notes")),
    });
    format!(
        r##"<!doctype html><html lang="{lang}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Hitos</title><style>
:root{{--bg:#f6f7f9;--panel:#fff;--ink:#1c2430;--muted:#5d6878;--line:#dde2e8;--accent:#1f6feb;--accent-ink:#fff;--bad:#b42318;--warn:#9a5b00;color-scheme:light}}
@media (prefers-color-scheme:dark){{:root{{--bg:#12161c;--panel:#1b2129;--ink:#e6ebf1;--muted:#9aa6b4;--line:#2c3540;--accent:#5b9bff;--accent-ink:#0b1220;--bad:#ff8a80;--warn:#f0c078;color-scheme:dark}}}}
[hidden]{{display:none!important}}
body{{margin:0;background:var(--bg);color:var(--ink);font:15px/1.45 system-ui,-apple-system,"Segoe UI",sans-serif}}
main{{max-width:980px;margin:0 auto;padding:28px 16px 48px;display:grid;gap:18px}}
h1{{margin:0;font-size:26px}} h2{{margin:0 0 12px;font-size:17px}}
header{{display:flex;flex-wrap:wrap;gap:8px 16px;align-items:center;justify-content:space-between}}
section{{background:var(--panel);border:1px solid var(--line);border-radius:10px;padding:18px 20px;min-width:0}}
section.ask{{border-left:4px solid var(--accent)}}
.meta{{color:var(--muted);font-size:13px}} .sr{{position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0 0 0 0)}}
form{{display:grid;grid-template-columns:minmax(0,1fr) auto;gap:12px;align-items:end}}
#new{{grid-template-columns:repeat(auto-fit,minmax(150px,1fr))}}
label{{display:grid;gap:4px;font-size:13px;color:var(--muted)}} label.inl{{display:inline-flex;gap:6px;align-items:center}}
input,select{{font:inherit;color:var(--ink);background:var(--bg);border:1px solid var(--line);border-radius:6px;padding:7px 9px;min-width:0}}
button{{font:inherit;font-weight:600;border:0;border-radius:6px;padding:8px 16px;background:var(--accent);color:var(--accent-ink);cursor:pointer}}
button.ghost{{background:none;color:var(--accent);padding:4px 8px;font-weight:500;font-size:13px}} button.ghost:hover{{text-decoration:underline}}
.tools{{display:flex;flex-wrap:wrap;gap:8px;align-items:center;margin-bottom:10px}} .tools input{{flex:1 1 220px}}
.tw{{overflow-x:auto}} table{{width:100%;border-collapse:collapse;font-size:14px}}
th,td{{text-align:left;padding:8px 6px;border-bottom:1px solid var(--line);vertical-align:top}} th{{color:var(--muted);font-weight:600;font-size:13px}}
td a{{color:inherit;text-decoration:none}} td a:hover b,td a:focus-visible b{{color:var(--accent);text-decoration:underline}} td.acts{{white-space:nowrap}}
.badge{{font-size:12px;color:var(--accent)}} .badge.warn,.late{{color:var(--warn)}}
details{{margin-top:12px}} summary{{cursor:pointer;color:var(--muted);font-size:14px}} ul.simple{{margin:8px 0 0;padding-left:18px}}
#msg{{margin:0;white-space:pre-line}} #msg.bad,#updmsg.bad{{color:var(--bad)}}
#updmsg .go,#msg .go{{display:inline-block;margin-top:10px;font-weight:600;background:var(--accent);color:var(--accent-ink);border-radius:6px;padding:8px 16px;text-decoration:none}}
a.link{{color:var(--accent)}}
#pfnew{{grid-template-columns:1fr}} fieldset{{border:1px solid var(--line);border-radius:6px;padding:8px 12px;display:grid;gap:4px;max-height:240px;overflow:auto}}
legend{{font-size:13px;color:var(--muted)}} label.chk{{display:flex;gap:8px;align-items:baseline;color:var(--ink);font-size:14px}} #pfnew button{{justify-self:start}}
</style></head><body><main>
<header><div><h1>Hitos</h1><p class="meta">{folder} · <button type="button" class="ghost" id="chdir">{chdir}</button>{who}</p></div><div class="tools" style="margin:0"><a class="link" href="/help?lang={lang}" target="_blank" rel="noopener">{help}</a><button type="button" class="ghost" id="setb" aria-expanded="false" aria-controls="settings">⚙ {settings}</button><button type="button" id="quit">{quit}</button></div></header>
<section id="settings" hidden><h2>{settings}</h2><p>{version}</p><p><button type="button" id="upd">{check}</button></p><p id="updmsg" role="status"></p><p class="meta">{upd_privacy}</p></section>
<form id="dirform" hidden><label>{dirlbl}<input name="path" value="{dirval}" autocomplete="off"></label><button>{dirok}</button></form>
{user_card}
<section><h2>{new}</h2><form id="new">
<label>{name}<input name="name" required value="{name_ph}"></label>
<label>{start}<input name="start" type="date" required></label>
<label>{cal}<select name="calendar">{cals}</select></label>
<label>{cur}<input name="currency" maxlength="3" placeholder="EUR" autocomplete="off" style="text-transform:uppercase"></label>
<label>{base}<select name="base"><option value="">{blank}</option>{base_opts}</select></label>
<button>{create}</button></form></section>
<section><h2>{mine}</h2>{rows}{tpl_html}{trash_html}</section>
<section><h2>{pf_new}</h2><p class="meta">{pf_hint}</p>{pf_html}</section>
<section><h2>{imp}</h2><p class="meta">{imp_hint}</p><form id="imp">
<label>{file}<input name="file" type="file" accept=".xml,.csv,.xlsx,.xls,.xlsm,.ods" required></label><button>{import}</button></form></section>
<p id="msg" role="status"></p>
<footer class="meta">Hitos {ver} · © 2026 Henry Rasenack · BUSL-1.1</footer>
</main><script>
const TOKEN="{tok}",S={strings},msg=document.getElementById("msg");
const d=new Date(),f=document.getElementById("new");f.start.value=d.getFullYear()+"-"+String(d.getMonth()+1).padStart(2,"0")+"-"+String(d.getDate()).padStart(2,"0");
function show(t,bad){{msg.textContent=t;msg.className=bad?"bad":""}}
async function post(url,body,headers){{
  try{{const r=await fetch(url,{{method:"POST",headers:Object.assign({{"x-hitos-token":TOKEN}},headers||{{"content-type":"application/json"}}),body}});const j=await r.json();
    if(!j.ok){{show(j.error||S.err,true);return null}}
    return j}}catch(e){{show(S.err+" "+e,true);return null}}
}}
function go(j){{
  if(!j)return;
  // Lo que la importación no pudo pasar igual se ve antes de abrir el plan.
  if(j.notes&&j.notes.length){{show(j.report+"\n"+j.notes.join("\n")+"\n");const a=document.createElement("a");a.href=j.url;a.className="go";a.textContent=S.open;msg.appendChild(a);a.focus();return}}
  if(j.url)location.href=j.url;else location.reload();
}}
f.addEventListener("submit",async e=>{{e.preventDefault();go(await post("/api/new",JSON.stringify({{name:f.name.value,start:f.start.value,calendar:f.calendar.value,currency:f.currency.value.trim().toUpperCase(),base:f.base.value}})))}});
const g=document.getElementById("imp");
g.addEventListener("submit",async e=>{{e.preventDefault();const x=g.file.files[0];if(!x)return;
  if(/\.mpp$/i.test(x.name)){{show(S.mpp,true);return}}
  go(await post("/api/import?name="+encodeURIComponent(x.name),await x.arrayBuffer(),{{"content-type":"application/octet-stream"}}))}});
const pf=document.getElementById("pfnew");if(pf)pf.addEventListener("submit",async e=>{{e.preventDefault();const files=[...pf.querySelectorAll("input[name=pf]:checked")].map(x=>x.value);
  go(await post("/api/portfolio",JSON.stringify({{name:pf.name.value,files}})))}});
const sb=document.getElementById("setb"),st=document.getElementById("settings");
sb.onclick=()=>{{st.hidden=!st.hidden;sb.setAttribute("aria-expanded",String(!st.hidden))}};
document.getElementById("upd").onclick=async()=>{{const m=document.getElementById("updmsg");m.className="";m.textContent=S.checking;
  let j;try{{j=await (await fetch("/api/update",{{method:"POST",headers:{{"x-hitos-token":TOKEN,"content-type":"application/json"}},body:"{{}}"}})).json()}}catch(e){{j={{ok:false,error:S.err}}}}
  if(!j.ok){{m.className="bad";m.textContent=j.error||S.err;return}}
  if(!j.newer){{m.textContent=S.latest.replace("{{version}}",j.installed);return}}
  m.textContent=S.newer.replace("{{latest}}",j.latest).replace("{{installed}}",j.installed)+" ";
  const a=document.createElement("a");a.href=j.download;a.target="_blank";a.rel="noopener";a.className="go";a.textContent=S.get;m.appendChild(a);
  if(j.notes){{const n=document.createElement("a");n.href=j.notes;n.target="_blank";n.rel="noopener";n.className="link";n.style.marginLeft="12px";n.textContent=S.notes;m.appendChild(n)}}}};
const u=document.getElementById("user");if(u)u.addEventListener("submit",async e=>{{e.preventDefault();if(await post("/api/user",JSON.stringify({{name:u.name.value}})))location.reload()}});
const who=document.getElementById("whoami");if(who)who.onclick=async()=>{{const n=prompt(S.user,who.dataset.n||"");if(n&&n.trim()&&await post("/api/user",JSON.stringify({{name:n}})))location.reload()}};
document.getElementById("chdir").onclick=()=>{{const df=document.getElementById("dirform");df.hidden=!df.hidden;if(!df.hidden)df.path.focus()}};
document.getElementById("dirform").addEventListener("submit",async e=>{{e.preventDefault();if(await post("/api/folder",JSON.stringify({{path:e.target.path.value}})))location.reload()}});
let closed=false;
document.getElementById("quit").onclick=async()=>{{if(!confirm(S.quit))return;closed=true;await post("/api/quit","{{}}");document.body.innerHTML="<main><p>"+S.bye+"</p></main>"}};
setInterval(()=>fetch("/ping").catch(()=>{{if(!closed){{closed=true;document.body.innerHTML="<main><p>"+S.gone+"</p></main>"}}}}),60000);
document.addEventListener("click",async e=>{{
  const b=e.target.closest("[data-op]");if(!b)return;const op=b.dataset.op,file=b.dataset.f;let name;
  if(op==="rename"){{name=prompt(S.rename,b.dataset.n);if(!name||!name.trim())return}}
  if(op==="delete"&&!confirm(S.del.replace("{{name}}",b.dataset.n)))return;
  if(await post("/api/file",JSON.stringify({{op,file,name}})))location.reload();
}});
const q=document.getElementById("q"),so=document.getElementById("sort"),tb=document.querySelector("#plans tbody");
function arrange(){{if(!tb)return;const t=(q.value||"").toLowerCase(),k=so.value,rows=[...tb.rows];
  for(const r of rows)r.hidden=!!t&&!(r.dataset.name+" "+r.dataset.file).toLowerCase().includes(t);
  rows.sort((a,b)=>k==="name"?a.dataset.name.localeCompare(b.dataset.name):k==="finish"?(a.dataset.finish||"9").localeCompare(b.dataset.finish||"9"):b.dataset.changed.localeCompare(a.dataset.changed));
  for(const r of rows)tb.appendChild(r)}}
if(q){{q.addEventListener("input",arrange);so.addEventListener("change",arrange)}}
</script></body></html>"##,
        lang = l.code(),
        ver = env!("CARGO_PKG_VERSION"),
        folder = t(msg!("cli.home.folder", path = dir.display().to_string())),
        chdir = t(msg!("cli.home.chdir")),
        who = if me.is_empty() { String::new() } else { format!(" · <button type=\"button\" class=\"ghost\" id=\"whoami\" data-n=\"{}\">{}</button>", esc(me), t(msg!("cli.home.you", user = me))) },
        help = t(msg!("cli.home.help")),
        quit = t(msg!("cli.home.quit")),
        dirlbl = t(msg!("cli.home.dir_label")),
        dirval = esc(&dir.display().to_string()),
        dirok = t(msg!("cli.home.dir_ok")),
        new = t(msg!("cli.home.new")),
        name = t(msg!("cli.home.name")),
        name_ph = t(msg!("cli.edit.default_project_name")),
        start = t(msg!("cli.home.start")),
        cal = t(msg!("cli.home.calendar")),
        cur = t(msg!("cli.home.currency")),
        base = t(msg!("cli.home.base")),
        blank = t(msg!("cli.home.blank")),
        create = t(msg!("cli.home.create")),
        mine = t(msg!("cli.home.mine")),
        imp = t(msg!("cli.home.import")),
        imp_hint = t(msg!("cli.home.import_hint")),
        file = t(msg!("cli.home.file")),
        import = t(msg!("cli.home.import_do")),
        strings = strings,
        pf_new = t(msg!("cli.home.pf_new")),
        settings = t(msg!("cli.home.settings")),
        version = t(msg!("cli.home.version", version = env!("CARGO_PKG_VERSION"))),
        check = t(msg!("cli.home.check_updates")),
        upd_privacy = t(msg!("cli.home.update_privacy")),
        pf_hint = t(msg!("cli.home.pf_hint")),
    )
}

pub(crate) fn redirect(mut s: &TcpStream, to: &str) {
    let _ = write!(s, "HTTP/1.1 303 See Other\r\nLocation: {to}\r\nContent-Length: 0\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n");
}

thread_local! {
    /// Name with which each open plan's server wrote its lock: "Exit" removes it with that
    /// same name even if the start screen's name changed afterwards.
    static BY: std::cell::RefCell<BTreeMap<PathBuf, String>> = const { std::cell::RefCell::new(BTreeMap::new()) };
}

/// Opens the plan with its own `hitos serve` (or reuses the one that already has it open) and gives its address.
pub(crate) fn open_plan(path: &Path, home: &str, open: &mut BTreeMap<PathBuf, (Child, u16)>) -> Result<String, String> {
    // Absolute: the plan's server runs in the plan's own folder, where a relative path would not resolve.
    let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let path = abs.as_path();
    if let Some((c, port)) = open.get_mut(path) {
        if matches!(c.try_wait(), Ok(None)) {
            return Ok(format!("http://127.0.0.1:{port}/"));
        }
        open.remove(path);
    }
    let port = TcpListener::bind(("127.0.0.1", 0)).and_then(|l| l.local_addr()).map(|a| a.port()).map_err(|e| e.to_string())?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let by = crate::who(&[]);
    BY.with(|b| b.borrow_mut().insert(path.to_path_buf(), by.clone()));
    let mut child = std::process::Command::new(exe)
        .arg("serve")
        .arg(path)
        .args(["--puerto", &port.to_string(), "--home", home, "--lang", lang().code(), "--triggers", "--by", &by])
        .current_dir(path.parent().unwrap_or(Path::new(".")))
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    // Its errors still go to the console, and the last ones are kept to explain why it did not open.
    let errors = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    if let Some(err) = child.stderr.take() {
        let errors = errors.clone();
        std::thread::spawn(move || {
            use std::io::BufRead;
            for line in std::io::BufReader::new(err).lines().map_while(Result::ok) {
                eprintln!("{line}");
                let mut e = errors.lock().unwrap();
                e.push(line);
                if e.len() > 20 {
                    e.remove(0);
                }
            }
        });
    }
    open.insert(path.to_path_buf(), (child, port));
    // Wait for it to listen so the browser is not taken to an empty page.
    for _ in 0..200 {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return Ok(format!("http://127.0.0.1:{port}/"));
        }
        if let Some((c, _)) = open.get_mut(path) {
            if !matches!(c.try_wait(), Ok(None)) {
                open.remove(path);
                // The thread finishes reading what it left written before exiting.
                std::thread::sleep(std::time::Duration::from_millis(100));
                return Err(errors.lock().unwrap().join("\n"));
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Ok(format!("http://127.0.0.1:{port}/"))
}

fn write_plan(path: &Path, doc: &Value) -> Result<(), String> {
    crate::write_atomic(path, serde_json::to_string_pretty(doc).unwrap() + "\n").map_err(|e| e.to_string())
}

/// Is there already a start screen for this folder? Returns its address.
fn running_home(dir: &Path) -> Option<String> {
    for p in PORTS {
        let Ok(mut s) = TcpStream::connect_timeout(&(std::net::Ipv4Addr::LOCALHOST, p).into(), std::time::Duration::from_millis(150)) else { continue };
        let _ = s.set_read_timeout(Some(std::time::Duration::from_millis(500)));
        if write!(s, "GET /ping HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n").is_err() {
            continue;
        }
        let mut body = String::new();
        let _ = s.read_to_string(&mut body);
        if body.contains("hitos-home") && body.contains(&format!("dir={}", dir.display())) {
            return Some(format!("http://127.0.0.1:{p}/"));
        }
    }
    None
}

/// New plan, empty or from a template or another plan in the folder.
fn new_plan(dir: &Path, body: &Value, l: Lang) -> Result<String, String> {
    let name = body["name"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from).unwrap_or_else(|| tr_in(l, &msg!("cli.edit.default_project_name")));
    let start = body["start"].as_str().unwrap_or("");
    let cal = body["calendar"].as_str().filter(|c| hitos_core::edit::PRESETS.contains(c)).unwrap_or("lun-vie-8-17");
    let mut doc = hitos_core::edit::new_project(&crate::cmd_edit::new_id(), &name, start, cal).map_err(|e| tr_in(l, &e))?;
    if let Some(c) = body["currency"].as_str().map(str::trim).filter(|c| c.len() == 3 && c.chars().all(|x| x.is_ascii_alphabetic())) {
        doc["project"]["currency"] = json!(c.to_uppercase());
    }
    let base = body["base"].as_str().unwrap_or("");
    let from = match (base.strip_prefix("tpl:"), base.strip_prefix("plan:")) {
        (Some(f), _) => Some(dir.join(TEMPLATES).join(plan_name(f).ok_or("?")?)),
        (_, Some(f)) => Some(dir.join(plan_name(f).ok_or("?")?)),
        _ => None,
    };
    if let Some(p) = from {
        let t = read_doc(&p).ok_or_else(|| tr_in(l, &msg!("cli.home.open_failed", file = p.display().to_string())))?;
        crate::cmd_edit::from_template(&mut doc, &t, start);
    }
    let doc = schedule_document(&doc, Options::default()).map(|x| x.0).map_err(|d| d.iter().map(|x| tr_in(l, &x.msg)).collect::<Vec<_>>().join("\n"))?;
    let f = free_name(dir, &name);
    write_plan(&dir.join(&f), &doc)?;
    Ok(f)
}

/// New portfolio with plans of the folder (§7.15).
fn new_portfolio(dir: &Path, body: &Value, l: Lang) -> Result<String, String> {
    let name = body["name"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from).unwrap_or_else(|| tr_in(l, &msg!("cli.home.pf_name_ph")));
    let plans: Vec<PathBuf> = body["files"].as_array().into_iter().flatten().filter_map(Value::as_str).filter_map(plan_name).map(|f| dir.join(f)).collect();
    let f = free_name(dir, &name);
    let doc = crate::cmd_portfolio::new_portfolio(&dir.join(&f), &name, &plans, l)?;
    write_plan(&dir.join(&f), &doc)?;
    Ok(f)
}

/// Import an MS Project XML or an Excel/CSV table. Returns the created file and the notes.
fn import(dir: &Path, src: &str, body: &[u8], l: Lang) -> Result<(String, Vec<String>, String), String> {
    let lower = src.to_lowercase();
    let stem = Path::new(src).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "plan".into());
    let (doc, report) = if [".csv", ".xlsx", ".xls", ".xlsm", ".ods"].iter().any(|e| lower.ends_with(e)) {
        let ext = Path::new(&lower).extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
        let tmp = std::env::temp_dir().join(format!("hitos-import-{}-{}.{ext}", std::process::id(), crate::cmd_edit::new_id()));
        std::fs::write(&tmp, body).map_err(|e| e.to_string())?;
        let rows = crate::cmd_import::table_rows(&tmp.display().to_string(), None);
        let _ = std::fs::remove_file(&tmp);
        let rows = rows.map_err(|(_, m)| m)?;
        let (id, today) = (crate::cmd_import::new_id(), crate::cmd_import::today());
        let o = hitos_core::table::TableOptions { id: &id, name: &stem, start: None, today: &today, calendar: "lun-vie-8-17", lang: l };
        hitos_core::table::import_table(&rows, &o).map_err(|e| tr_in(l, &e))?
    } else {
        hitos_core::mspdi::import_mspdi(&String::from_utf8_lossy(body), l).map_err(|e| tr_in(l, &e))?
    };
    // A plan that cannot be scheduled is not saved: the reason is given.
    let doc = schedule_document(&doc, Options::default()).map(|x| x.0).map_err(|d| {
        let why: Vec<String> = d.iter().filter(|x| x.severity == "error").map(|x| format!("[{}] {}", x.code, tr_in(l, &x.msg))).collect();
        format!("{}\n{}", tr_in(l, &msg!("cli.home.import_failed")), why.join("\n"))
    })?;
    let project = doc["project"]["name"].as_str().map(String::from).unwrap_or(stem);
    let f = free_name(dir, &project);
    write_plan(&dir.join(&f), &doc)?;
    let notes: Vec<String> = report.notes.values().map(|n| format!("[{}] {} ({})", n.code, n.message(l), n.items.len())).collect();
    let text = tr_in(l, &msg!("cli.home.imported", file = &f, notes = notes.len()));
    Ok((f, notes, text))
}

/// What is tied to a plan by its name moves with it: its history (`.hitos-history/<name>`) and its
/// link requests. So a new plan with the name of a deleted one does not inherit its history.
/// The lock, which no longer belongs to anyone (checked earlier), is removed.
fn move_side(from: &Path, to: &Path) {
    let parent = |p: &Path| p.parent().unwrap_or(Path::new(".")).to_path_buf();
    if let (Some(a), Some(b)) = (from.file_name(), to.file_name()) {
        let h = parent(from).join(".hitos-history").join(a);
        if h.is_dir() {
            let d = parent(to).join(".hitos-history");
            let _ = std::fs::create_dir_all(&d);
            let _ = std::fs::rename(&h, d.join(b));
        }
    }
    let side = |p: &Path, ext: &str| PathBuf::from(format!("{}{ext}", p.display()));
    if side(from, ".requests").exists() {
        let _ = std::fs::rename(side(from, ".requests"), side(to, ".requests"));
    }
    let _ = std::fs::remove_file(side(from, ".lock"));
}

/// After a plan's file is renamed, the portfolios (`subprojects`) and plans (`references`) in the same folder that
/// pointed to the old file point to the new one, so they keep showing it. Plans open in the editor are left alone.
fn relink(dir: &Path, from: &Path, to: &Path, busy: &dyn Fn(&Path) -> bool) {
    let norm = |p: &Path| std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf()).to_string_lossy().to_lowercase();
    let old = norm(from);
    let Ok(list) = std::fs::read_dir(dir) else { return };
    for f in list.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "hitos")) {
        if f == to || busy(&f) {
            continue;
        }
        let Some(mut doc) = read_doc(&f) else { continue };
        let at = f.display().to_string();
        let mut changed = false;
        for key in ["subprojects", "references"] {
            for e in doc[key].as_array_mut().into_iter().flatten() {
                let Some(s) = e["source"].as_str() else { continue };
                if norm(&crate::cmd_multi::source_path(&at, s)) == old {
                    e["source"] = json!(crate::cmd_portfolio::relative_to(f.parent().unwrap_or(dir), to));
                    changed = true;
                }
            }
        }
        if changed {
            let _ = write_plan(&f, &doc);
        }
    }
}

/// Rename, duplicate, delete (to the trash), recover and templates. An open plan is not renamed or deleted.
fn file_op(dir: &Path, body: &Value, open: &BTreeMap<PathBuf, (Child, u16)>, l: Lang) -> Result<(), String> {
    let file = body["file"].as_str().and_then(plan_name).ok_or_else(|| tr_in(l, &msg!("cli.serve.unauthorized")))?.to_string();
    // Opened from here, or with a live lock from another `hitos serve` (another console, another computer).
    let me = crate::who(&[]);
    let busy = |p: &Path| open.get(p).is_some() || matches!(presence::mode(&Value::Null, &p.display().to_string(), &me, true), Mode::Locked(_));
    let move_to = |from: &Path, to_dir: &Path| -> Result<(), String> {
        std::fs::create_dir_all(to_dir).map_err(|e| e.to_string())?;
        let stem = from.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let target = to_dir.join(free_name(to_dir, &stem));
        std::fs::rename(from, &target).map_err(|e| e.to_string())?;
        move_side(from, &target);
        Ok(())
    };
    match body["op"].as_str().unwrap_or("") {
        "rename" => {
            let p = dir.join(&file);
            if busy(&p) {
                return Err(tr_in(l, &msg!("cli.home.close_first")));
            }
            let name = body["name"].as_str().map(str::trim).filter(|s| !s.is_empty()).ok_or("?")?;
            let mut doc = read_doc(&p).ok_or_else(|| tr_in(l, &msg!("cli.home.open_failed", file = &file)))?;
            doc["project"]["name"] = json!(name);
            write_plan(&p, &doc)?;
            let new = free_name(dir, name);
            if hitos_core::edit::slug(name) != file.trim_end_matches(".hitos") {
                std::fs::rename(&p, dir.join(&new)).map_err(|e| e.to_string())?;
                move_side(&p, &dir.join(&new));
                relink(dir, &p, &dir.join(&new), &busy);
            }
            Ok(())
        }
        "duplicate" => {
            let mut doc = read_doc(&dir.join(&file)).ok_or_else(|| tr_in(l, &msg!("cli.home.open_failed", file = &file)))?;
            let name = tr_in(l, &msg!("cli.home.copy_of", name = doc["project"]["name"].as_str().unwrap_or(&file)));
            doc["project"]["name"] = json!(name);
            doc["project"]["id"] = json!(crate::cmd_edit::new_id());
            write_plan(&dir.join(free_name(dir, &name)), &doc)
        }
        "template" => {
            let doc = read_doc(&dir.join(&file)).ok_or_else(|| tr_in(l, &msg!("cli.home.open_failed", file = &file)))?;
            let t = dir.join(TEMPLATES);
            std::fs::create_dir_all(&t).map_err(|e| e.to_string())?;
            write_plan(&t.join(free_name(&t, file.trim_end_matches(".hitos"))), &doc)
        }
        "delete" => {
            let p = dir.join(&file);
            if busy(&p) {
                return Err(tr_in(l, &msg!("cli.home.close_first")));
            }
            move_to(&p, &dir.join(TRASH))
        }
        "restore" => move_to(&dir.join(TRASH).join(&file), dir),
        "untemplate" => std::fs::remove_file(dir.join(TEMPLATES).join(&file)).map_err(|e| e.to_string()),
        _ => Err("?".into()),
    }
}

pub fn run(args: &[String]) {
    let mut dir = args.get(1).filter(|a| !a.starts_with('-')).map(PathBuf::from).unwrap_or_else(default_folder);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        fail(3, &tx!("cli.err.write", path = dir.display().to_string(), error = e));
    }
    // Absolute, so the plans it opens (each in its own folder) and the list of open ones agree.
    dir = std::path::absolute(&dir).unwrap_or(dir);
    let no_browser = args.iter().any(|a| a == "--no-abrir");
    // A single start screen per folder: if there is one already, that one opens.
    if let Some(u) = running_home(&dir) {
        println!("{}", tx!("cli.home.already", url = &u));
        if !no_browser {
            open_browser(&u);
        }
        return;
    }
    let listener = PORTS.clone().find_map(|p| TcpListener::bind(("127.0.0.1", p)).ok()).unwrap_or_else(|| fail(3, &tx!("cli.serve.no_port")));
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    let url = format!("http://127.0.0.1:{port}/");
    let tok = token();
    println!("{}", tx!("cli.home.listening", url = &url, path = dir.display().to_string()));
    if !no_browser {
        open_browser(&url);
    }
    let origins = [format!("http://127.0.0.1:{port}"), format!("http://localhost:{port}")];
    let mut open: BTreeMap<PathBuf, (Child, u16)> = BTreeMap::new();
    // Without a console window nobody can close it: it quits after fifteen minutes with no tab
    // (the page calls /ping every minute) and no open plan still running.
    let last_seen = Arc::new(AtomicI64::new(hitos_runtime::now_secs()));
    let plan_ports = Arc::new(Mutex::new(Vec::<u16>::new()));
    if crate::windowless() {
        let (last_seen, plan_ports) = (last_seen.clone(), plan_ports.clone());
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(60));
            let plans_open = plan_ports.lock().unwrap().iter().any(|p| TcpStream::connect(("127.0.0.1", *p)).is_ok());
            if plans_open {
                last_seen.store(hitos_runtime::now_secs(), Ordering::SeqCst);
            } else if hitos_runtime::now_secs() - last_seen.load(Ordering::SeqCst) > 900 {
                std::process::exit(0);
            }
        });
    }
    for (stream, req) in crate::serve::requests(listener) {
        last_seen.store(hitos_runtime::now_secs(), Ordering::SeqCst);
        *plan_ports.lock().unwrap() = open.values().map(|(_, p)| *p).collect();
        if !crate::serve::host_ok(&req, &origins) {
            respond(&stream, 403, "text/plain; charset=utf-8", tr_in(lang(), &msg!("cli.serve.unauthorized")).as_bytes());
            continue;
        }
        let header = |k: &str| req.headers.iter().find(|(h, _)| h == k).map(|(_, v)| v.as_str());
        let l = query(&req.path, "lang").and_then(Lang::parse).unwrap_or(lang());
        let path = req.path.split('?').next().unwrap_or("").to_string();
        let me = presence::user_name().unwrap_or_default();
        if path.starts_with("/api/") {
            let origin_ok = header("origin").is_none_or(|o| origins.iter().any(|x| x == o));
            if header("x-hitos-token") != Some(tok.as_str()) || !origin_ok {
                json_reply(&stream, 403, json!({"ok": false, "error": tr_in(l, &msg!("cli.serve.unauthorized"))}));
                continue;
            }
        }
        let body: Value = if req.method == "POST" && path != "/api/import" { serde_json::from_slice(&req.body).unwrap_or(Value::Null) } else { Value::Null };
        let open_url = |f: &str| format!("/open?f={}&t={tok}", urlenc(f));
        let reply = |r: Result<Value, String>| match r {
            Ok(v) => json_reply(&stream, 200, v),
            Err(e) => json_reply(&stream, 422, json!({"ok": false, "error": e})),
        };
        match (req.method.as_str(), path.as_str()) {
            ("GET", "/") => {
                open.retain(|_, (c, _)| matches!(c.try_wait(), Ok(None)));
                respond(&stream, 200, "text/html; charset=utf-8", page(l, &dir, &tok, &open, &me).as_bytes());
            }
            ("GET", "/ping") => respond(&stream, 200, "text/plain; charset=utf-8", format!("hitos-home\ndir={}\n", dir.display()).as_bytes()),
            ("GET", "/help") => respond(&stream, 200, "text/html; charset=utf-8", crate::help::page(l).as_bytes()),
            // A list link: carries the token in the address because a link sends no headers.
            ("GET", "/open") => {
                let f = query(&req.path, "f").map(pct_decode).unwrap_or_default();
                if query(&req.path, "t") != Some(tok.as_str()) || plan_name(&f).is_none() || !dir.join(&f).is_file() {
                    respond(&stream, 403, "text/plain; charset=utf-8", tr_in(l, &msg!("cli.serve.unauthorized")).as_bytes());
                    continue;
                }
                let opened = open_plan(&dir.join(&f), &url, &mut open);
                *plan_ports.lock().unwrap() = open.values().map(|(_, p)| *p).collect();
                match opened {
                    Ok(u) => redirect(&stream, &u),
                    Err(why) => {
                        let text = tr_in(l, &msg!("cli.home.open_failed", file = &f));
                        let text = if why.trim().is_empty() { text } else { format!("{text}\n\n{why}") };
                        respond(&stream, 422, "text/plain; charset=utf-8", text.as_bytes())
                    }
                }
            }
            ("POST", "/api/new") => reply(new_plan(&dir, &body, l).map(|f| {
                println!("{}", tr_in(l, &msg!("cli.home.created", file = &f)));
                json!({"ok": true, "url": open_url(&f)})
            })),
            // Only when the user presses "Check for updates".
            ("POST", "/api/update") => json_reply(&stream, 200, crate::upgrade::latest_json(l)),
            ("POST", "/api/portfolio") => reply(new_portfolio(&dir, &body, l).map(|f| {
                println!("{}", tr_in(l, &msg!("cli.home.created", file = &f)));
                json!({"ok": true, "url": open_url(&f)})
            })),
            ("POST", "/api/import") => {
                let src = query(&req.path, "name").map(pct_decode).unwrap_or_default();
                reply(import(&dir, &src, &req.body, l).map(|(f, notes, text)| {
                    println!("{text}");
                    for n in &notes {
                        println!("  {n}");
                    }
                    json!({"ok": true, "url": open_url(&f), "report": text, "notes": notes})
                }))
            }
            ("POST", "/api/file") => reply(file_op(&dir, &body, &open, l).map(|_| json!({"ok": true}))),
            ("POST", "/api/user") => reply(
                body["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).ok_or_else(|| "?".to_string()).and_then(|n| presence::set_user_name(n)).map(|_| json!({"ok": true})),
            ),
            ("POST", "/api/folder") => {
                let p = PathBuf::from(body["path"].as_str().unwrap_or("").trim());
                let r = if p.as_os_str().is_empty() {
                    Err("?".to_string())
                } else {
                    std::fs::create_dir_all(&p).map_err(|e| tr_in(l, &msg!("cli.err.write", path = p.display().to_string(), error = e)))
                };
                if r.is_ok() {
                    dir = std::path::absolute(&p).unwrap_or(p);
                }
                reply(r.map(|_| json!({"ok": true})));
            }
            // Exit: closes the open plans (removing their edit lock) and the start screen.
            ("POST", "/api/quit") => {
                for (p, (c, _)) in open.iter_mut() {
                    let _ = c.kill();
                    let _ = c.wait();
                    let by = BY.with(|b| b.borrow().get(p).cloned()).unwrap_or_else(|| me.clone());
                    presence::remove_lock(&p.display().to_string(), &by);
                }
                json_reply(&stream, 200, json!({"ok": true}));
                println!("{}", tr_in(l, &msg!("cli.home.bye")));
                std::process::exit(0);
            }
            _ => respond(&stream, 404, "text/plain; charset=utf-8", tr_in(l, &msg!("cli.serve.not_found")).as_bytes()),
        }
    }
}

/// On Windows, if the executable was opened with a double-click, the console is its own: then it starts the
/// start screen instead of showing the help.
#[cfg(windows)]
pub fn double_clicked() -> bool {
    extern "system" {
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
    }
    let mut ids = [0u32; 4];
    // SAFETY: a valid buffer and its size are passed.
    unsafe { GetConsoleProcessList(ids.as_mut_ptr(), ids.len() as u32) == 1 }
}

#[cfg(not(windows))]
pub fn double_clicked() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_nombres_de_plan_de_la_carpeta() {
        assert_eq!(plan_name("obra.hitos"), Some("obra.hitos"));
        assert_eq!(plan_name("../x.hitos"), None);
        assert_eq!(plan_name("C:x.hitos"), None);
        assert_eq!(plan_name("a\\b.hitos"), None);
        assert_eq!(plan_name("obra.json"), None);
        assert_eq!(pct_decode(&urlenc("Línea 1.hitos")), "Línea 1.hitos");
        assert_eq!(query("/open?f=a.hitos&t=x", "t"), Some("x"));
    }

    #[test]
    fn eliminar_recuperar_duplicar_y_plantilla() {
        let dir = std::env::temp_dir().join(format!("hitos-home-{}", crate::cmd_edit::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let doc = json!({"hitos": "0.1", "project": {"id": "p", "name": "Obra", "start": "2027-01-04"}, "items": [], "links": []});
        write_plan(&dir.join("obra.hitos"), &doc).unwrap();
        let open = BTreeMap::new();
        let op = |o: &str, f: &str, n: Option<&str>| file_op(&dir, &json!({"op": o, "file": f, "name": n}), &open, Lang::Es);
        op("duplicate", "obra.hitos", None).unwrap();
        assert_eq!(plans(&dir, "").len(), 2);
        op("template", "obra.hitos", None).unwrap();
        assert_eq!(sub_plans(&dir, TEMPLATES).len(), 1);
        op("delete", "obra.hitos", None).unwrap();
        assert_eq!(sub_plans(&dir, TRASH), vec![("obra.hitos".to_string(), "Obra".to_string())]);
        op("restore", "obra.hitos", None).unwrap();
        assert!(dir.join("obra.hitos").is_file());
        // A portfolio and a plan that point to it follow the new file name.
        let pf = json!({"hitos": "0.1", "project": {"name": "Cartera", "start": "2027-01-04"}, "subprojects": [{"id": "o", "source": "obra.hitos"}]});
        write_plan(&dir.join("cartera.hitos"), &pf).unwrap();
        let other = json!({"hitos": "0.1", "project": {"name": "Otra", "start": "2027-01-04"}, "items": [], "links": [], "references": [{"id": "o", "source": "./obra.hitos"}]});
        write_plan(&dir.join("otra.hitos"), &other).unwrap();
        op("rename", "obra.hitos", Some("Nave Norte")).unwrap();
        assert_eq!(read_doc(&dir.join("nave-norte.hitos")).unwrap()["project"]["name"], "Nave Norte");
        assert_eq!(read_doc(&dir.join("cartera.hitos")).unwrap()["subprojects"][0]["source"], "nave-norte.hitos");
        assert_eq!(read_doc(&dir.join("otra.hitos")).unwrap()["references"][0]["source"], "nave-norte.hitos");
        std::fs::remove_file(dir.join("cartera.hitos")).unwrap();
        std::fs::remove_file(dir.join("otra.hitos")).unwrap();
        // From a template: copies its tasks.
        let t = json!({"hitos": "0.1", "project": {"start": "2027-01-04"}, "items": [{"id": "T1", "type": "task", "duration": "P2D"}], "links": []});
        write_plan(&dir.join(TEMPLATES).join("base.hitos"), &t).unwrap();
        let f = new_plan(&dir, &json!({"name": "Desde plantilla", "start": "2027-02-01", "base": "tpl:base.hitos", "currency": "usd"}), Lang::Es).unwrap();
        let d = read_doc(&dir.join(&f)).unwrap();
        assert_eq!(d["items"].as_array().unwrap().len(), 1);
        assert_eq!(d["project"]["currency"], "USD");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
