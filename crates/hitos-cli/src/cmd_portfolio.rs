// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Portfolio (§7.15): a program shown as an overview of its plans, in the terminal (`hitos portfolio`) and in
//! the browser (`hitos serve` on a program file, opened from the start screen).
//!
//! Read-only for the plans: they are read and calculated in memory. The only file written is the portfolio's
//! own: the last known dates of each plan (for when its file cannot be read), one snapshot per week (to show
//! what changed since last week) and the manager's note on each plan.

use crate::lang::{lang, tr_in};
use crate::serve::{host_ok, json_reply, open_browser, requests, respond, token};
use crate::fail;
use hitos_core::portfolio::{gantt, portfolio, Member};
use hitos_core::{msg, Lang};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

/// Returns true if the command belongs to this module and has already run.
pub fn dispatch(cmd: &str, args: &[String]) -> bool {
    match cmd {
        "portfolio" | "cartera" => run(args),
        _ => return false,
    }
    true
}

/// A program document: plans listed in `subprojects` instead of own items (§5.1).
pub(crate) fn is_portfolio(doc: &Value) -> bool {
    doc["subprojects"].is_array()
}

fn read_json(p: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(p).ok()?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

/// Today's date as a day number (days since 1970-01-01).
fn today() -> i64 {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    secs.div_euclid(86400)
}

fn day_of(s: &str) -> Option<i64> {
    hitos_core::calendar::parse_instant(s).map(|x| x.0.div_euclid(1440))
}

/// Path of each plan, by subproject id.
pub(crate) fn plan_paths(file: &str, doc: &Value) -> BTreeMap<String, PathBuf> {
    doc["subprojects"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| Some((e["id"].as_str()?.to_string(), crate::cmd_multi::source_path(file, e["source"].as_str()?))))
        .collect()
}

/// The overview of the portfolio in `file`, calculated now. Also returns the program document as read.
/// With `with_gantt`, also the items of every plan for the combined Gantt chart (`gantt`).
pub(crate) fn data(file: &str, today: Option<i64>, l: Lang, with_gantt: bool) -> Result<(Value, Value), String> {
    let doc = read_json(Path::new(file)).ok_or_else(|| tr_in(l, &msg!("cli.pf.cannot_read", file = file)))?;
    if !is_portfolio(&doc) {
        return Err(tr_in(l, &msg!("cli.pf.not_portfolio", file = file)));
    }
    let paths = plan_paths(file, &doc);
    let members: Vec<Member> = doc["subprojects"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["id"].as_str())
        .map(|id| {
            let p = paths.get(id);
            let plan = p.and_then(|p| read_json(p));
            let refs = match (&plan, p) {
                (Some(d), Some(p)) => crate::cmd_refs::read_refs(&p.display().to_string(), d, false, None),
                _ => BTreeMap::new(),
            };
            Member { id: id.to_string(), doc: plan, refs }
        })
        .collect();
    let mut out = portfolio(&doc, &members, today, l);
    out["name"] = doc["project"]["name"].clone();
    if with_gantt {
        out["gantt"] = gantt(&doc, &members);
    }
    for p in out["projects"].as_array_mut().into_iter().flatten() {
        if let Some(f) = p["id"].as_str().and_then(|id| paths.get(id)) {
            p["file"] = json!(f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
        }
    }
    Ok((out, doc))
}

/// Snapshots kept per plan: about half a year of weeks.
const HISTORY: usize = 26;

fn ymd(day: i64) -> String {
    hitos_core::calendar::format_instant(day * 1440)[..10].to_string()
}

/// Keeps in the portfolio file the dates of each plan that could be read (`lastKnown`), for the day it cannot,
/// and the first reading of each week (`history`), to compare with next week. Writes only when something changed.
pub(crate) fn keep_last_known(file: &str, doc: &Value, out: &Value, today: i64) {
    let mut d = doc.clone();
    let mut changed = false;
    let monday = today - (hitos_core::calendar::weekday(today) - 1);
    for e in d["subprojects"].as_array_mut().into_iter().flatten() {
        let Some(p) = out["projects"].as_array().into_iter().flatten().find(|p| p["id"] == e["id"]) else { continue };
        if p["status"] == "unavailable" || !p["finish"].is_string() {
            continue;
        }
        let known = json!({"name": p["name"], "start": p["start"], "finish": p["finish"]});
        if e["lastKnown"] != known {
            e["lastKnown"] = known;
            changed = true;
        }
        let this_week = e["history"].as_array().into_iter().flatten().any(|h| h["date"].as_str().and_then(day_of).is_some_and(|x| x >= monday));
        if !this_week {
            let mut snap = json!({"date": ymd(today), "status": p["status"], "finish": p["finish"]});
            for k in ["finishVarianceDays", "cost"] {
                if !p[k].is_null() {
                    snap[k] = p[k].clone();
                }
            }
            if !e["history"].is_array() {
                e["history"] = json!([]);
            }
            let h = e["history"].as_array_mut().unwrap();
            h.push(snap);
            let extra = h.len().saturating_sub(HISTORY);
            h.drain(..extra);
            changed = true;
        }
    }
    if changed {
        let _ = crate::write_atomic(file, serde_json::to_string_pretty(&d).unwrap() + "\n");
    }
}

/// Path of `to` relative to the folder `from`, with `..` if needed; absolute if they share no root.
pub(crate) fn relative_to(from: &Path, to: &Path) -> String {
    let abs = |p: &Path| std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    let (from, to) = (abs(from), abs(to));
    let a: Vec<Component> = from.components().collect();
    let b: Vec<Component> = to.components().collect();
    if a.first() != b.first() {
        return to.to_string_lossy().into_owned();
    }
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut parts: Vec<String> = vec!["..".into(); a.len() - common];
    parts.extend(b[common..].iter().map(|c| c.as_os_str().to_string_lossy().into_owned()));
    parts.join("/")
}

/// Subproject id from a file name: letters, digits, `-` and `_`, unique in the portfolio.
fn sub_id(path: &Path, taken: &[String]) -> String {
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    let base: String = stem.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    let base = base.trim_matches('-').to_string();
    let base = if base.is_empty() { "plan".to_string() } else { base };
    let mut id = base.clone();
    let mut n = 2;
    while taken.contains(&id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

/// A new portfolio document with these plans; sources relative to the portfolio's folder.
pub(crate) fn new_portfolio(file: &Path, name: &str, plans: &[PathBuf], l: Lang) -> Result<Value, String> {
    if plans.is_empty() {
        return Err(tr_in(l, &msg!("cli.pf.no_plans")));
    }
    let dir = file.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut ids: Vec<String> = vec![];
    let mut subs = vec![];
    let mut start: Option<String> = None;
    for p in plans {
        let doc = read_json(p).ok_or_else(|| tr_in(l, &msg!("cli.pf.cannot_read", file = p.display().to_string())))?;
        if is_portfolio(&doc) {
            return Err(tr_in(l, &msg!("cli.pf.nested", file = p.display().to_string())));
        }
        if let Some(s) = doc["project"]["start"].as_str().map(|s| s.get(..10).unwrap_or(s).to_string()) {
            if start.as_ref().is_none_or(|x| &s < x) {
                start = Some(s);
            }
        }
        let id = sub_id(p, &ids);
        ids.push(id.clone());
        subs.push(json!({"id": id, "source": relative_to(dir, p), "name": doc["project"]["name"]}));
    }
    let id = crate::cmd_import::new_id();
    Ok(json!({"hitos": "0.1", "project": {"id": id, "name": name, "start": start.unwrap_or_else(crate::cmd_import::today)}, "subprojects": subs}))
}

fn opt<'a>(args: &'a [String], name: &str) -> Option<&'a String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1))
}

/// The manager's note on a plan, kept in the portfolio file with its date; an empty text removes it.
pub(crate) fn set_note(file: &str, id: &str, text: &str, today: i64, l: Lang) -> Result<(), String> {
    let mut doc = read_json(Path::new(file)).ok_or_else(|| tr_in(l, &msg!("cli.pf.cannot_read", file = file)))?;
    let text: String = text.trim().chars().take(2000).collect();
    let e = doc["subprojects"]
        .as_array_mut()
        .into_iter()
        .flatten()
        .find(|e| e["id"] == id)
        .ok_or_else(|| tr_in(l, &msg!("cli.pf.no_such_plan", id = id)))?;
    let Value::Object(m) = e else { return Err(tr_in(l, &msg!("cli.pf.no_such_plan", id = id))) };
    if text.is_empty() {
        m.remove("note");
        m.remove("noteDate");
    } else {
        m.insert("note".into(), json!(text));
        m.insert("noteDate".into(), json!(ymd(today)));
    }
    crate::write_atomic(file, serde_json::to_string_pretty(&doc).unwrap() + "\n").map_err(|e| tr_in(l, &msg!("cli.err.write", path = file, error = e)))
}

/// File name for a report or draft: the portfolio's name and today's date.
fn out_name(out: &Value, today: i64, ext: &str) -> String {
    let name: String = out["name"].as_str().unwrap_or("portfolio").chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    let name = name.trim_matches('-');
    format!("{}-{}.{ext}", if name.is_empty() { "portfolio" } else { name }, ymd(today))
}

/// The overview as one HTML file that works without Hitos: the same page with the data inside and nothing to click
/// that needs the program. To send by e-mail or print to PDF.
pub(crate) fn report_html(out: &Value, l: Lang) -> String {
    page(l, "", "", Some(out))
}

/// `hitos portfolio <portfolio.hitos> [--json] [--hoy YYYY-MM-DD]` and `hitos portfolio new <portfolio.hitos> --nombre N <plan.hitos>…`.
fn run(args: &[String]) {
    let usage = || -> ! { fail(2, &tx!("cli.usage.portfolio")) };
    let l = lang();
    if args.get(1).map(String::as_str) == Some("new") {
        let file = args.get(2).filter(|a| !a.starts_with('-')).unwrap_or_else(|| usage());
        let name = opt(args, "--nombre").or(opt(args, "--name")).cloned().unwrap_or_else(|| {
            Path::new(file).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
        });
        let skip: Vec<usize> = ["--nombre", "--name"].iter().filter_map(|k| args.iter().position(|a| a == k)).flat_map(|i| [i, i + 1]).collect();
        let plans: Vec<PathBuf> = args.iter().enumerate().skip(3).filter(|(i, a)| !skip.contains(i) && !a.starts_with('-')).map(|(_, a)| PathBuf::from(a)).collect();
        if Path::new(file).exists() {
            fail(3, &tx!("cli.pf.exists", file = file));
        }
        let doc = new_portfolio(Path::new(file), &name, &plans, l).unwrap_or_else(|e| fail(3, &e));
        crate::write_atomic(file, serde_json::to_string_pretty(&doc).unwrap() + "\n").unwrap_or_else(|e| fail(3, &tx!("cli.err.write", path = file, error = e)));
        println!("{}", tx!("cli.pf.created", file = file, n = plans.len()));
        return;
    }
    let file = args.get(1).filter(|a| !a.starts_with('-')).unwrap_or_else(|| usage());
    let day = match opt(args, "--hoy").or(opt(args, "--today")) {
        Some(d) => day_of(d).unwrap_or_else(|| usage()),
        None => today(),
    };
    let report = opt(args, "--html").is_some() || opt(args, "--eml").is_some();
    let (out, doc) = data(file, Some(day), l, report).unwrap_or_else(|e| fail(3, &e));
    keep_last_known(file, &doc, &out, day);
    let write = |path: &str, text: &str| {
        crate::write_atomic(path, text.to_string()).unwrap_or_else(|e| fail(3, &tx!("cli.err.write", path = path, error = e)));
        println!("{}", tx!("cli.pf.written", file = path));
    };
    let mut done = false;
    if let Some(p) = opt(args, "--html") {
        write(p, &report_html(&out, l));
        done = true;
    }
    if let Some(p) = opt(args, "--eml") {
        let name = out["name"].as_str().unwrap_or("");
        write(p, &hitos_core::portfolio::eml(&out, name, &report_html(&out, l), &out_name(&out, day, "html"), l));
        done = true;
    }
    if done {
        return;
    }
    if args.iter().any(|a| a == "--json") {
        println!("{}", serde_json::to_string_pretty(&out).unwrap());
        return;
    }
    println!("{}", hitos_core::portfolio::text(&out, out["name"].as_str().unwrap_or(""), l));
}

/// `hitos serve` on a portfolio file: the overview in the browser, refreshed while it is open.
pub(crate) fn serve(args: &[String], file: &str) {
    let l0 = lang();
    let fixed: Option<u16> = opt(args, "--puerto").map(|p| p.parse().unwrap_or_else(|_| fail(2, &tx!("cli.serve.invalid_port"))));
    let listener = match fixed {
        Some(p) => std::net::TcpListener::bind(("127.0.0.1", p)).unwrap_or_else(|_| fail(3, &tx!("cli.serve.port_busy", port = p))),
        None => (0..20u16).find_map(|i| std::net::TcpListener::bind(("127.0.0.1", 7311 + i)).ok()).unwrap_or_else(|| fail(3, &tx!("cli.serve.no_port"))),
    };
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    let url = format!("http://127.0.0.1:{port}/");
    let tok = token();
    println!("{}", tx!("cli.serve.listening", file = file, url = &url));
    if args.iter().any(|a| a == "--abrir") {
        open_browser(&url);
    }
    let home = opt(args, "--home").filter(|h| h.starts_with("http://127.0.0.1:")).cloned().unwrap_or_default();
    let origins = [format!("http://127.0.0.1:{port}"), format!("http://localhost:{port}")];
    // Opened from the start screen or without a console window, it closes after fifteen minutes with nobody.
    let last_seen = std::sync::Arc::new(std::sync::atomic::AtomicI64::new(hitos_runtime::now_secs()));
    if !home.is_empty() || crate::windowless() {
        let last_seen = last_seen.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(30));
            if hitos_runtime::now_secs() - last_seen.load(std::sync::atomic::Ordering::SeqCst) > 900 {
                std::process::exit(0);
            }
        });
    }
    let mut open = BTreeMap::new();
    for (stream, req) in requests(listener) {
        if !host_ok(&req, &origins) {
            respond(&stream, 403, "text/plain; charset=utf-8", tr_in(l0, &msg!("cli.serve.unauthorized")).as_bytes());
            continue;
        }
        last_seen.store(hitos_runtime::now_secs(), std::sync::atomic::Ordering::SeqCst);
        let header = |k: &str| req.headers.iter().find(|(h, _)| h == k).map(|(_, v)| v.as_str());
        let query = |k: &str| req.path.split_once('?').and_then(|(_, q)| q.split('&').find_map(|kv| kv.strip_prefix(&format!("{k}=")[..])));
        let l = query("lang").or(header("x-hitos-lang")).and_then(Lang::parse).unwrap_or(l0);
        let path = req.path.split('?').next().unwrap_or("").to_string();
        if path.starts_with("/api/") {
            let origin_ok = header("origin").is_none_or(|o| origins.iter().any(|x| x == o));
            if header("x-hitos-token") != Some(tok.as_str()) || !origin_ok {
                json_reply(&stream, 403, json!({"ok": false, "error": tr_in(l, &msg!("cli.serve.unauthorized"))}));
                continue;
            }
        }
        match (req.method.as_str(), path.as_str()) {
            ("GET", "/") => respond(&stream, 200, "text/html; charset=utf-8", page(l, &tok, &home, None).as_bytes()),
            ("GET", "/api/portfolio") => match data(file, Some(today()), l, query("gantt") == Some("1")) {
                Ok((out, doc)) => {
                    keep_last_known(file, &doc, &out, today());
                    let mut out = out;
                    out["ok"] = json!(true);
                    json_reply(&stream, 200, out);
                }
                Err(e) => json_reply(&stream, 422, json!({"ok": false, "error": e})),
            },
            // The report as one HTML file, or an e-mail draft with it attached; the page saves what comes back.
            ("GET", "/api/report") | ("GET", "/api/eml") => match data(file, Some(today()), l, true) {
                Ok((out, _)) => {
                    let html = report_html(&out, l);
                    let name = out["name"].as_str().unwrap_or("");
                    let reply = if path == "/api/report" {
                        json!({"ok": true, "file": out_name(&out, today(), "html"), "content": html})
                    } else {
                        json!({"ok": true, "file": out_name(&out, today(), "eml"), "content": hitos_core::portfolio::eml(&out, name, &html, &out_name(&out, today(), "html"), l)})
                    };
                    json_reply(&stream, 200, reply);
                }
                Err(e) => json_reply(&stream, 422, json!({"ok": false, "error": e})),
            },
            ("POST", "/api/note") => {
                let body: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
                match set_note(file, body["id"].as_str().unwrap_or(""), body["text"].as_str().unwrap_or(""), today(), l) {
                    Ok(()) => json_reply(&stream, 200, json!({"ok": true})),
                    Err(e) => json_reply(&stream, 422, json!({"ok": false, "error": e})),
                }
            }
            // A row's link: carries the token in the address because a link sends no headers.
            ("GET", "/open") => {
                let id = query("s").map(crate::home::pct_decode).unwrap_or_default();
                let target = read_json(Path::new(file)).map(|d| plan_paths(file, &d)).and_then(|m| m.get(&id).cloned());
                match (query("t") == Some(tok.as_str()), target) {
                    (true, Some(p)) if p.is_file() => match crate::home::open_plan(&p, &url, &mut open) {
                        Ok(u) => crate::home::redirect(&stream, &u),
                        Err(why) => respond(&stream, 422, "text/plain; charset=utf-8", format!("{}\n\n{why}", tr_in(l, &msg!("cli.home.open_failed", file = p.display().to_string()))).as_bytes()),
                    },
                    (true, Some(p)) => respond(&stream, 404, "text/plain; charset=utf-8", tr_in(l, &msg!("cli.pf.cannot_read", file = p.display().to_string())).as_bytes()),
                    _ => respond(&stream, 403, "text/plain; charset=utf-8", tr_in(l, &msg!("cli.serve.unauthorized")).as_bytes()),
                }
            }
            _ => respond(&stream, 404, "text/plain; charset=utf-8", tr_in(l, &msg!("cli.serve.not_found")).as_bytes()),
        }
    }
}

/// The overview page. It asks the server for the data and draws it; texts come in the page's language.
/// With `data`, a report: the data goes inside the page and nothing needs the server.
fn page(l: Lang, tok: &str, home: &str, data: Option<&Value>) -> String {
    let t = |k: &'static str| tr_in(l, &hitos_core::i18n::Msg::new(k));
    let keys = [
        "cli.pf.h_status", "cli.pf.h_project", "cli.pf.h_why", "cli.pf.h_finish", "cli.pf.h_slip", "cli.pf.h_progress", "cli.pf.h_cost", "cli.pf.h_next",
        "cli.pf.h_late", "cli.pf.h_deps", "cli.pf.h_updated", "cli.pf.red", "cli.pf.amber", "cli.pf.green", "cli.pf.unavailable", "cli.pf.finish_all",
        "cli.pf.refreshed", "cli.pf.open", "cli.pf.back", "cli.pf.timeline", "cli.pf.deps_title", "cli.pf.no_deps", "cli.pf.days", "cli.pf.days_ago",
        "cli.pf.baseline", "cli.pf.today", "cli.pf.failed", "cli.pf.late_title", "cli.pf.owner", "cli.pf.readonly", "cli.pf.empty",
        "cli.pf.h_trend", "cli.pf.worse", "cli.pf.better", "cli.pf.same", "cli.pf.since", "cli.pf.was", "cli.pf.no_history", "cli.pf.ms_title",
        "cli.pf.ms_none", "cli.pf.ms_date", "cli.pf.ms_plan", "cli.pf.ms_name", "cli.pf.ms_state", "cli.pf.ms_who", "cli.pf.ms_deadline",
        "cli.pf.ov_title", "cli.pf.ov_none", "cli.pf.ov_line", "cli.pf.ov_hint", "cli.pf.totals", "cli.pf.budget", "cli.pf.forecast",
        "cli.pf.variance", "cli.pf.mixed", "cli.pf.note_title", "cli.pf.note_ph", "cli.pf.note_save", "cli.pf.note_saved", "cli.pf.note_on",
        "cli.pf.report", "cli.pf.eml", "cli.pf.print", "cli.pf.report_of", "cli.pf.worse_n", "cli.pf.day_ago",
        "cli.pf.tab_overview", "cli.pf.tab_gantt", "cli.pf.g_show", "cli.pf.g_plans", "cli.pf.g_phases", "cli.pf.g_all", "cli.pf.g_critical",
        "cli.pf.g_progress", "cli.pf.g_baseline", "cli.pf.g_unavailable", "cli.pf.g_hint", "cli.pf.g_expand", "cli.pf.delay", "cli.pf.gone",
    ];
    let strings: serde_json::Map<String, Value> = keys.iter().map(|k| (k.trim_start_matches("cli.pf.").to_string(), json!(t(k)))).collect();
    let locale = match l {
        Lang::De => "de-DE",
        Lang::EnUs => "en-US",
        Lang::Es => "es-ES",
        Lang::En => "en-GB",
    };
    PAGE.replace("%%LANG%%", l.code())
        .replace("%%TITLE%%", &crate::home::esc(&t("cli.pf.title_page")))
        .replace("%%TOKEN%%", tok)
        .replace("%%HOME%%", &serde_json::to_string(home).unwrap().replace("</", "<\\/"))
        .replace("%%LOCALE%%", locale)
        .replace("%%T%%", &Value::Object(strings).to_string().replace("</", "<\\/"))
        .replace("%%DATA%%", &data.map_or("null".to_string(), |d| d.to_string().replace("</", "<\\/")))
}

const PAGE: &str = include_str!("./portfolio.html");
