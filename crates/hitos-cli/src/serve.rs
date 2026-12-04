// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! `hitos serve`: opens a plan in the browser and saves each edit to the file, with history.
//! Only listens on 127.0.0.1. Each session has a random token only the served viewer knows,
//! so another page open in the browser cannot change the plan.

use crate::cmd_edit::try_commit;
use crate::cmd_refs::{add_ops, plans_near, read_refs, refresh_ops};
use crate::lang::{lang, tr_in};
use crate::presence::{self, Mode};
use crate::{diag_json, export_html, fail, load, opt, who};
use hitos_core::{input_hash, msg, schedule_document, Lang, Options};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};

const MAX_BODY: usize = 64 * 1024 * 1024;

/// The WASM engine for editing in the browser: --wasm, HITOS_WASM, next to the executable or in dist/.
fn find_wasm(args: &[String]) -> Option<PathBuf> {
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
    let mut c: Vec<PathBuf> = vec![];
    if let Some(p) = opt(args, "--wasm") {
        c.push(p.into());
    }
    if let Ok(p) = std::env::var("HITOS_WASM") {
        c.push(p.into());
    }
    if let Some(d) = &exe_dir {
        c.push(d.join("hitos.wasm"));
        c.push(d.join("../../dist/hitos.wasm"));
    }
    c.push("dist/hitos.wasm".into());
    c.into_iter().find(|p| p.is_file())
}

/// Session token: 32 hex digits from the operating system's secure random source.
pub(crate) fn token() -> String {
    hitos_runtime::agents::new_token()
}

pub(crate) struct Req {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// Requests already read, in order of arrival. Each connection is read on its own thread: an open connection
/// without data (the browser opens some in advance) does not block the others. They are served one at a time.
pub(crate) fn requests(listener: TcpListener) -> impl Iterator<Item = (TcpStream, Req)> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for s in listener.incoming().flatten() {
            let tx = tx.clone();
            std::thread::spawn(move || {
                if let Some(r) = read_req(&s) {
                    let _ = tx.send((s, r));
                }
            });
        }
    });
    rx.into_iter()
}

/// Only callers addressing the server by its local address are served: a page pointing its own
/// domain at 127.0.0.1 (DNS rebinding) cannot read the plan or the session key.
pub(crate) fn host_ok(req: &Req, origins: &[String]) -> bool {
    req.headers.iter().find(|(h, _)| h == "host").is_some_and(|(_, v)| origins.iter().any(|o| o.strip_prefix("http://") == Some(v.as_str())))
}

pub(crate) fn read_req(s: &TcpStream) -> Option<Req> {
    let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(20)));
    let _ = s.set_write_timeout(Some(std::time::Duration::from_secs(20)));
    let mut r = BufReader::new(s.try_clone().ok()?);
    let mut line = String::new();
    (&mut r).take(16 * 1024).read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_string();
    let path = parts.next()?.to_string();
    let mut headers = vec![];
    loop {
        if headers.len() > 200 {
            return None;
        }
        let mut h = String::new();
        (&mut r).take(16 * 1024).read_line(&mut h).ok()?;
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            headers.push((k.trim().to_lowercase(), v.trim().to_string()));
        }
    }
    let len: usize = headers.iter().find(|(k, _)| k == "content-length").and_then(|(_, v)| v.parse().ok()).unwrap_or(0);
    if len > MAX_BODY {
        return None;
    }
    let mut body = vec![0; len];
    r.read_exact(&mut body).ok()?;
    Some(Req { method, path, headers, body })
}

pub(crate) fn respond(mut s: &TcpStream, code: u16, ctype: &str, body: &[u8]) {
    let reason = match code {
        200 => "OK",
        403 => "Forbidden",
        404 => "Not Found",
        422 => "Unprocessable Entity",
        _ => "Error",
    };
    let head = format!("HTTP/1.1 {code} {reason}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", body.len());
    let _ = s.write_all(head.as_bytes());
    let _ = s.write_all(body);
}

pub(crate) fn json_reply(s: &TcpStream, code: u16, v: Value) {
    respond(s, code, "application/json; charset=utf-8", v.to_string().as_bytes());
}

pub(crate) fn open_browser(url: &str) {
    let r = if cfg!(windows) {
        std::process::Command::new("cmd").args(["/C", "start", "", url]).spawn()
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(url).spawn()
    } else {
        std::process::Command::new("xdg-open").arg(url).spawn()
    };
    if r.is_err() {
        eprintln!("{}", tx!("cli.serve.no_browser", url = url));
    }
}

thread_local! {
    /// Last good read of the plan: path, content hash and document.
    static LAST: std::cell::RefCell<Option<(String, u64, Value)>> = const { std::cell::RefCell::new(None) };
}

/// The plan as it is on disk, without re-parsing it if its content has not changed since last time
/// (content is compared, not the date: on FAT or a network folder the date has one-second resolution).
/// If the file cannot be read or is half-written at this moment (OneDrive, another program), serves the
/// last good read instead of closing the server; only at startup, with none, is it an error.
fn cached(file: &str) -> Value {
    use std::hash::{Hash, Hasher};
    let Ok(bytes) = std::fs::read(file) else {
        return LAST.with(|c| c.borrow().as_ref().filter(|x| x.0 == file).map(|x| x.2.clone())).unwrap_or_else(|| load(file));
    };
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    let key = h.finish();
    let hit = LAST.with(|c| c.borrow().as_ref().filter(|x| x.0 == file && x.1 == key).map(|x| x.2.clone()));
    if let Some(v) = hit {
        return v;
    }
    match serde_json::from_slice::<Value>(&bytes) {
        Ok(v) => {
            LAST.with(|c| *c.borrow_mut() = Some((file.to_string(), key, v.clone())));
            v
        }
        Err(_) => LAST.with(|c| c.borrow().as_ref().filter(|x| x.0 == file).map(|x| x.2.clone())).unwrap_or_else(|| load(file)),
    }
}

/// Rereads the referenced plans (§5.5). If editable and any changed, saves what was seen in their
/// cache as one more history change and returns its message.
fn sync_refs(file: &str, editable: bool, l: Lang) -> Option<String> {
    let doc = cached(file);
    if !editable || doc["references"].as_array().is_none_or(|r| r.is_empty()) {
        return None;
    }
    let loaded = read_refs(file, &doc, false, None);
    let (ops, names) = refresh_ops(&doc, &loaded);
    if ops.is_empty() {
        return None;
    }
    let label = tr_in(l, &msg!("cli.ref.refreshed", names = names.join(", ")));
    match try_commit(file, &doc, &ops, &label, "hitos", false, l) {
        Ok(c) => {
            println!("{}", c.message);
            Some(c.message)
        }
        Err(_) => None,
    }
}

/// Scheduled plan for display: with the referenced plans just read, even if it cannot be saved. If the file
/// was last calculated by another engine, `computed.readEngine` says which (the viewer warns when it is newer).
fn shown(file: &str) -> Value {
    let d = cached(file);
    let read = d["computed"]["engine"].as_str().filter(|e| *e != hitos_core::ENGINE).map(String::from);
    let mut out = if hitos_core::reference::uses_references(&d) {
        let loaded = read_refs(file, &d, false, None);
        hitos_core::reference::schedule_with(&d, &loaded, Options::default()).map(|x| x.0).unwrap_or(d)
    } else {
        schedule_document(&d, Options::default()).map(|x| x.0).unwrap_or(d)
    };
    if let (Some(e), Some(c)) = (read, out.get_mut("computed").and_then(Value::as_object_mut)) {
        c.insert("readEngine".into(), Value::String(e));
    }
    out
}

/// Own copy of someone else's plan: another project (new id), with this person as owner.
fn own_copy(file: &str, me: &str) -> Result<String, String> {
    let mut d = cached(file);
    if let Some(o) = d.as_object_mut() {
        o.shift_remove("computed");
    }
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |x| x.as_nanos());
    let h = format!("{:032x}", (t ^ ((std::process::id() as u128) << 64)).wrapping_mul(0x9E37_79B9_7F4A_7C15_F39C_C060_5CED_C835));
    d["project"]["id"] = json!(format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32]));
    d["project"]["owner"] = json!(me);
    let stem = file.strip_suffix(".hitos").unwrap_or(file);
    let tag = hitos_core::edit::slug(me);
    let path = (1..).map(|n| if n == 1 { format!("{stem}-{tag}.hitos") } else { format!("{stem}-{tag}-{n}.hitos") }).find(|p| !Path::new(p).exists()).unwrap();
    crate::write_atomic(&path, serde_json::to_string_pretty(&d).unwrap() + "\n").map_err(|e| e.to_string())?;
    Ok(path)
}

/// Whether there is something to undo and redo in the plan's history: the viewer enables its buttons or not.
fn hist_state(file: &str, l: Lang) -> Value {
    let (u, r) = hitos_runtime::history::History::open(Path::new(file), l).map(|h| h.state()).unwrap_or((false, false));
    json!({"undo": u, "redo": r})
}

/// A saved plan (history version or daily copy) comes back as one more change: it is scheduled,
/// written and kept in the history, so it can also be undone.
fn restore(file: &str, doc: Value, by: &str, label: &str, l: Lang) -> Result<Value, String> {
    let mut clean = doc;
    clean.as_object_mut().map(|o| o.shift_remove("computed"));
    let (computed, _) = schedule_document(&clean, Options::default()).map_err(|d| d.iter().map(|x| tr_in(l, &x.msg)).collect::<Vec<_>>().join("\n"))?;
    let mut before = cached(file);
    before.as_object_mut().map(|o| o.shift_remove("computed"));
    crate::write_atomic(file, serde_json::to_string_pretty(&computed).unwrap() + "\n").map_err(|e| e.to_string())?;
    if let Ok(h) = hitos_runtime::history::History::open(Path::new(file), l) {
        h.record(&before, &clean, &[], by, label)?;
    }
    Ok(computed)
}

/// A plan from the history or a daily copy, without touching the file.
fn stored(file: &str, body: &Value, l: Lang) -> Result<Value, String> {
    let h = hitos_runtime::history::History::open(Path::new(file), l)?;
    if let Some(day) = body["backup"].as_str() {
        let p = h.backups().into_iter().find(|(d, _)| d == day).map(|x| x.1).ok_or_else(|| tr_in(l, &msg!("cli.serve.not_found")))?;
        let t = std::fs::read_to_string(p).map_err(|e| e.to_string())?;
        return serde_json::from_str(&t).map_err(|e| e.to_string());
    }
    let n = body["n"].as_u64().or_else(|| body["n"].as_str().and_then(|s| s.parse().ok())).ok_or_else(|| tr_in(l, &msg!("cli.serve.not_found")))?;
    let which = body["which"].as_str().unwrap_or("after");
    if !matches!(which, "before" | "after") {
        return Err(tr_in(l, &msg!("cli.serve.not_found")));
    }
    h.snapshot(n, which)
}

/// Plan rules for the viewer: each trigger with its state on this computer, recent runs,
/// available recipes and configured connectors (without secrets: there are none in any file).
fn triggers_json(file: &str, doc: &Value, l: Lang) -> Value {
    let rt = hitos_runtime::Runtime::open(Path::new(file), doc, None).map(|mut r| {
        r.lang = l;
        r
    });
    let Ok(rt) = rt else { return json!({"triggers": [], "runs": [], "recipes": [], "connectors": {}}) };
    let defs: Vec<&Value> = doc["triggers"].as_array().into_iter().flatten().collect();
    let triggers: Vec<Value> = rt
        .triggers(doc)
        .into_iter()
        .map(|t| {
            let def = defs.iter().find(|d| d["id"] == t.id.as_str()).cloned().cloned().unwrap_or(Value::Null);
            json!({"id": t.id, "event": t.event, "state": t.state, "note": t.note, "def": def})
        })
        .collect();
    let mut runs = rt.runs();
    runs.reverse();
    runs.truncate(30);
    let recipes: Vec<Value> = hitos_core::edit::RECIPES
        .iter()
        .map(|(id, desc, en)| json!({"id": id, "name": if l == Lang::Es { id } else { en }, "text": tr_in(l, &hitos_core::Msg::new(desc))}))
        .collect();
    let connectors = std::fs::read_to_string(rt.dir.join("connectors.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(json!({}));
    json!({"triggers": triggers, "runs": runs, "recipes": recipes, "connectors": connectors})
}

/// A connector in `connectors.json` (outside the plan). Never stores a secret: fields with passwords or
/// keys can only name an environment variable (`…Env`).
fn set_connector(file: &str, doc: &Value, alias: &str, cfg: &Value, l: Lang) -> Result<(), String> {
    let rt = hitos_runtime::Runtime::open(Path::new(file), doc, None)?;
    connector_ok(alias, cfg, l)?;
    write_connector(&rt.dir.join("connectors.json"), alias, cfg)
}

/// A valid alias, and a configuration that names its secrets but never holds them.
fn connector_ok(alias: &str, cfg: &Value, l: Lang) -> Result<(), String> {
    if alias.trim().is_empty() || alias.contains(['/', '\\', '"']) {
        return Err(tr_in(l, &msg!("cli.serve.bad_alias")));
    }
    if let Some(o) = cfg.as_object() {
        for k in o.keys() {
            let low = k.to_lowercase();
            if ["password", "secret", "token", "apikey", "api_key", "key"].iter().any(|w| low.contains(w)) && !low.ends_with("env") {
                return Err(tr_in(l, &msg!("cli.serve.no_secrets", field = k)));
            }
        }
    }
    Ok(())
}

/// Sets (or, with `null`, removes) one alias of a `connectors.json`.
fn write_connector(p: &Path, alias: &str, cfg: &Value) -> Result<(), String> {
    let mut all = std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(json!({}));
    if all.get("connectors").is_some() {
        if cfg.is_null() { all["connectors"].as_object_mut().map(|o| o.shift_remove(alias)); } else { all["connectors"][alias] = cfg.clone(); }
    } else if cfg.is_null() {
        all.as_object_mut().map(|o| o.shift_remove(alias));
    } else {
        all[alias] = cfg.clone();
    }
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    crate::write_atomic(p, serde_json::to_string_pretty(&all).unwrap() + "\n").map_err(|e| e.to_string())
}

/// Connects an AI for every plan of this user on this computer. It is checked first; the key goes to the
/// system's credential store and the rest to the user's `connectors.json`. Returns the check's message.
fn connect_ai(alias: &str, cfg: &Value, key: Option<&str>, l: Lang) -> Result<String, String> {
    connector_ok(alias, cfg, l)?;
    let p = hitos_runtime::user_connectors_path().ok_or_else(|| tr_in(l, &msg!("cli.serve.no_config_dir")))?;
    let ok = hitos_runtime::agents::check(cfg, key).map_err(|e| tr_in(l, &e))?;
    let mut cfg = cfg.clone();
    if let Some(k) = key.map(str::trim).filter(|k| !k.is_empty()) {
        let name = format!("Hitos/{alias}");
        hitos_runtime::secret::set(&name, k).map_err(|e| tr_in(l, &e))?;
        cfg["credential"] = json!(name);
        cfg.as_object_mut().map(|o| o.shift_remove("tokenEnv"));
    }
    write_connector(&p, alias, &cfg)?;
    Ok(tr_in(l, &ok))
}

/// Removes an AI connected for every plan, with its stored key.
fn disconnect_ai(alias: &str) -> Result<(), String> {
    let Some(p) = hitos_runtime::user_connectors_path() else { return Ok(()) };
    let all = std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(json!({}));
    if let Some(name) = all[alias]["credential"].as_str() {
        hitos_runtime::secret::delete(name);
    }
    write_connector(&p, alias, &Value::Null)
}

/// After a change, if --triggers was requested, the runtime makes one pass and reports what it did.
fn runtime_pass(file: &str, doc: &Value, args: &[String], l: Lang) -> Vec<String> {
    if !args.iter().any(|a| a == "--triggers") {
        return vec![];
    }
    let open = hitos_runtime::Runtime::open(Path::new(file), doc, opt(args, "--state").map(Path::new)).map(|mut rt| {
        rt.lang = l;
        rt
    });
    match open.and_then(|rt| rt.pass(doc, false, false)) {
        Ok(p) => p.lines,
        Err(e) => vec![format!("runtime: {e}")],
    }
}

pub fn run(args: &[String]) {
    let file = args.get(1).filter(|a| !a.starts_with('-')).unwrap_or_else(|| fail(2, &tx!("cli.serve.usage"))).clone();
    // A portfolio (a program) opens as the overview of its plans, not in the plan editor.
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    if serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')).is_ok_and(|d| crate::cmd_portfolio::is_portfolio(&d)) {
        return crate::cmd_portfolio::serve(args, &file);
    }
    cached(&file);
    let wasm = find_wasm(args);
    let fixed: Option<u16> = opt(args, "--puerto").map(|p| p.parse().unwrap_or_else(|_| fail(2, &tx!("cli.serve.invalid_port"))));
    let listener = match fixed {
        // A requested port that is busy is reported as is: the same one is not retried twenty times.
        Some(p) => TcpListener::bind(("127.0.0.1", p)).unwrap_or_else(|_| fail(3, &tx!("cli.serve.port_busy", port = p))),
        None => (0..20u16).find_map(|i| TcpListener::bind(("127.0.0.1", 7311 + i)).ok()).unwrap_or_else(|| fail(3, &tx!("cli.serve.no_port"))),
    };
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    let url = format!("http://127.0.0.1:{port}/");
    let tok = token();
    println!("{}", tx!("cli.serve.listening", file = &file, url = &url));
    match &wasm {
        Some(w) => println!("{}", tx!("cli.serve.engine", path = w.display())),
        None => println!("{}", tx!("cli.serve.no_wasm")),
    }
    if args.iter().any(|a| a == "--abrir") {
        open_browser(&url);
    }
    let by = who(args);
    let home = opt(args, "--home").filter(|h| h.starts_with("http://127.0.0.1:")).cloned().unwrap_or_default();
    let origins = [format!("http://127.0.0.1:{port}"), format!("http://localhost:{port}")];
    // Owner and ongoing edit (§5.5). While this session can edit, it keeps `<file>.lock`.
    let mut forced = false;
    let since = hitos_runtime::iso(hitos_runtime::now_secs());
    let held = Arc::new(AtomicBool::new(false));
    // The lock follows the tab: the viewer polls every few seconds; if nobody polls for two minutes,
    // the plan is free for others. Opened from the start screen or without a console window, it closes
    // after fifteen minutes with nobody.
    let last_seen = Arc::new(std::sync::atomic::AtomicI64::new(hitos_runtime::now_secs()));
    {
        let (held, file, by, since, last_seen) = (held.clone(), file.clone(), by.clone(), since.clone(), last_seen.clone());
        let from_home = opt(args, "--home").is_some() || crate::windowless();
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(30));
            let idle = hitos_runtime::now_secs() - last_seen.load(Ordering::SeqCst);
            if held.load(Ordering::SeqCst) {
                if idle > 120 {
                    presence::remove_lock(&file, &by);
                    held.store(false, Ordering::SeqCst);
                } else {
                    let _ = presence::write_lock(&file, &by, &since);
                }
            }
            if from_home && idle > 900 {
                presence::remove_lock(&file, &by);
                std::process::exit(0);
            }
        });
    }
    presence::remove_on_exit(&file, &by);
    // File hash after the last reference refresh and its message: any tab that
    // polls while the file stays like this knows the change came from another plan and reloads it.
    let mut last_refs: Option<(String, String)> = None;
    // HIT-M029: consecutive automatic refreshes without anyone editing. If they do not stop, it pauses.
    let mut auto: Vec<std::time::Instant> = vec![];
    let mut paused = false;
    match presence::mode(&cached(&file), &file, &by, false) {
        Mode::Owner(o) => println!("{}", tx!("cli.serve.ro_owner", owner = o)),
        Mode::Locked(l) => println!("{}", tx!("cli.serve.ro_lock", user = l.user, host = l.host, since = l.since)),
        Mode::Edit => {}
    }
    for (stream, req) in requests(listener) {
        if !host_ok(&req, &origins) {
            respond(&stream, 403, "text/plain; charset=utf-8", tr_in(lang(), &msg!("cli.serve.unauthorized")).as_bytes());
            continue;
        }
        last_seen.store(hitos_runtime::now_secs(), Ordering::SeqCst);
        let header = |k: &str| req.headers.iter().find(|(h, _)| h == k).map(|(_, v)| v.as_str());
        let body: Value = if req.method == "POST" { serde_json::from_slice(&req.body).unwrap_or(Value::Null) } else { Value::Null };
        // Response language: the request's ("lang" in the body, ?lang= or X-Hitos-Lang), otherwise the CLI's.
        let query_lang = req.path.split_once('?').and_then(|(_, q)| q.split('&').find_map(|kv| kv.strip_prefix("lang=")));
        let l = body["lang"].as_str().or(query_lang).or(header("x-hitos-lang")).and_then(Lang::parse).unwrap_or(lang());
        if req.path.starts_with("/api/") {
            let origin_ok = header("origin").is_none_or(|o| origins.iter().any(|x| x == o));
            if header("x-hitos-token") != Some(tok.as_str()) || !origin_ok {
                json_reply(&stream, 403, json!({"ok": false, "error": tr_in(l, &msg!("cli.serve.unauthorized"))}));
                continue;
            }
        }
        let current = || shown(&file);
        let mode = presence::mode(&cached(&file), &file, &by, forced);
        let editable = matches!(mode, Mode::Edit);
        if editable != held.load(Ordering::SeqCst) {
            if editable {
                let _ = presence::write_lock(&file, &by, &since);
            } else {
                presence::remove_lock(&file, &by);
            }
            held.store(editable, Ordering::SeqCst);
        }
        let read_only = |stream: &TcpStream| {
            let m = match &mode {
                Mode::Owner(o) => msg!("cli.serve.ro_owner", owner = o),
                Mode::Locked(lk) => msg!("cli.serve.ro_lock", user = &lk.user, host = &lk.host, since = &lk.since),
                Mode::Edit => msg!("cli.serve.default_label"),
            };
            json_reply(stream, 409, json!({"ok": false, "error": tr_in(l, &m), "mode": presence::mode_json(&mode)}));
        };
        let path = req.path.split('?').next().unwrap_or("").to_string();
        if req.method == "POST" && path != "/api/ref/resume" {
            auto.clear();
        }
        if !editable && req.method == "POST" && matches!(path.as_str(), "/api/apply" | "/api/undo" | "/api/redo" | "/api/ref/add" | "/api/ref/remove" | "/api/ref/refresh" | "/api/requests/answer" | "/api/connectors" | "/api/triggers/state" | "/api/runs/decide" | "/api/history/name") {
            read_only(&stream);
            continue;
        }
        match (req.method.as_str(), path.as_str()) {
            ("GET", "/") => {
                if let Some(m) = sync_refs(&file, editable, l) {
                    last_refs = Some((input_hash(&cached(&file)), m));
                }
                let mut a: Vec<String> = vec![];
                if let Some(w) = &wasm {
                    a.push("--wasm".into());
                    a.push(w.display().to_string());
                }
                let html = export_html(&current(), &a).replace("/*HITOS_SERVER*/false", "true").replace("/*HITOS_TOKEN*/\"\"", &format!("\"{tok}\""))
                    .replace("/*HITOS_MODE*/null", &presence::mode_json(&mode).to_string())
                    // Opened from the start screen (`hitos start`): the viewer offers to go back to "My plans".
                    .replace("/*HITOS_HOME*/\"\"", &serde_json::to_string(&home).unwrap());
                respond(&stream, 200, "text/html; charset=utf-8", html.as_bytes());
            }
            ("GET", "/help") => respond(&stream, 200, "text/html; charset=utf-8", crate::help::page(l).as_bytes()),
            ("GET", "/api/plan") => json_reply(&stream, 200, json!({"document": current()})),
            // The viewer polls every few seconds: the referenced plans are also reread here.
            // Only when the user presses "Check for updates" in Settings.
            ("GET", "/api/update") => json_reply(&stream, 200, crate::upgrade::latest_json(l)),
            ("GET", "/api/version") => {
                if let Some(m) = sync_refs(&file, editable && !paused, l) {
                    last_refs = Some((input_hash(&cached(&file)), m));
                    let t = std::time::Instant::now();
                    auto.retain(|x| t.duration_since(*x).as_secs() < 180);
                    auto.push(t);
                    if auto.len() >= 8 {
                        paused = true;
                        println!("[HIT-M029] {}", tr_in(l, &msg!("cli.rq.unstable")));
                    }
                }
                let cur = cached(&file);
                let hash = input_hash(&cur);
                let refs = last_refs.as_ref().filter(|(h, _)| *h == hash).map(|x| x.1.clone());
                json_reply(&stream, 200, json!({"hash": hash, "mode": presence::mode_json(&mode), "refs": refs, "history": hist_state(&file, l),
                    "requests": crate::requests::incoming(&file, &cur), "linkStates": crate::requests::outgoing_states(&file, &cur),
                    "unstable": if paused { Value::String(tr_in(l, &msg!("cli.rq.unstable"))) } else { Value::Null }}))
            }
            ("POST", "/api/takeover") => match &mode {
                Mode::Owner(o) => {
                    forced = true;
                    let label = tr_in(l, &msg!("cli.serve.takeover", user = &by, owner = o));
                    let doc = cached(&file);
                    if let Ok(h) = hitos_runtime::history::History::open(Path::new(&file), l) {
                        let mut clean = doc.clone();
                        clean.as_object_mut().map(|x| x.shift_remove("computed"));
                        let _ = h.record(&clean, &clean, &[], &by, &label);
                    }
                    println!("{label}");
                    let _ = presence::write_lock(&file, &by, &since);
                    held.store(true, Ordering::SeqCst);
                    json_reply(&stream, 200, json!({"ok": true, "message": label, "mode": presence::mode_json(&Mode::Edit)}));
                }
                _ => read_only(&stream),
            },
            // Other projects (§5.5): only the server can read their files.
            ("GET", "/api/plans") => json_reply(&stream, 200, json!({"plans": plans_near(&file, &cached(&file))})),
            ("POST", p @ ("/api/ref/add" | "/api/ref/remove" | "/api/ref/refresh")) => {
                let doc = cached(&file);
                let r: Result<(Vec<Value>, String), String> = match p {
                    "/api/ref/add" => add_ops(&file, &doc, body["path"].as_str().unwrap_or("").trim(), None, l),
                    "/api/ref/remove" => {
                        let id = body["id"].as_str().unwrap_or("");
                        hitos_core::edit::reference_remove(&doc, id).map(|o| (o, tr_in(l, &msg!("cli.ref.removed", name = id)))).map_err(|e| tr_in(l, &e))
                    }
                    _ => {
                        let loaded = read_refs(&file, &doc, true, None);
                        let (o, names) = refresh_ops(&doc, &loaded);
                        Ok((o, tr_in(l, &msg!("cli.ref.refreshed", names = names.join(", ")))))
                    }
                };
                match r {
                    Ok((ops, _)) if ops.is_empty() => json_reply(&stream, 200, json!({"ok": true, "document": current(), "message": tr_in(l, &msg!("cli.ref.up_to_date"))})),
                    Ok((ops, label)) => match try_commit(&file, &doc, &ops, &label, &by, false, l) {
                        Ok(c) => {
                            println!("{}", c.message);
                            json_reply(&stream, 200, json!({"ok": true, "document": current(), "message": c.message, "warnings": c.warnings}))
                        }
                        Err(d) => json_reply(&stream, 422, json!({"ok": false, "diagnostics": d.iter().map(|x| diag_json(x, l)).collect::<Vec<_>>()})),
                    },
                    Err(e) => json_reply(&stream, 422, json!({"ok": false, "error": e})),
                }
            }
            ("POST", "/api/ref/resume") => {
                paused = false;
                auto.clear();
                json_reply(&stream, 200, json!({"ok": true}))
            }
            ("POST", "/api/requests/answer") => {
                let doc = cached(&file);
                match crate::requests::answer(&file, &doc, body["id"].as_str().unwrap_or(""), body["action"].as_str().unwrap_or(""), &by, l) {
                    Ok((ops, label, answered)) => {
                        let applied = if ops.is_empty() { Ok(None) } else { try_commit(&file, &doc, &ops, &label, &by, false, l).map(Some) };
                        match applied {
                            Ok(c) => {
                                let _ = crate::requests::save(&file, &answered);
                                let message = c.map_or(label.clone(), |c| c.message);
                                println!("{message}");
                                json_reply(&stream, 200, json!({"ok": true, "document": current(), "message": message}))
                            }
                            Err(d) => json_reply(&stream, 422, json!({"ok": false, "diagnostics": d.iter().map(|x| diag_json(x, l)).collect::<Vec<_>>()})),
                        }
                    }
                    Err(e) => json_reply(&stream, 422, json!({"ok": false, "error": e})),
                }
            }
            ("POST", "/api/copy") => match own_copy(&file, &by) {
                Ok(p) => json_reply(&stream, 200, json!({"ok": true, "path": p})),
                Err(e) => json_reply(&stream, 422, json!({"ok": false, "error": e})),
            },
            ("POST", "/api/apply") => {
                let ops = body["ops"].as_array().cloned().unwrap_or_default();
                let default_label = tr_in(l, &msg!("cli.serve.default_label"));
                let label = body["label"].as_str().unwrap_or(&default_label);
                match try_commit(&file, &cached(&file), &ops, label, &by, false, l) {
                    Ok(c) => {
                        println!("{}", c.message);
                        let rt = runtime_pass(&file, &c.document, args, l);
                        for l in &rt {
                            println!("  {l}");
                        }
                        // If the viewer already has this same result (`expect`), the whole plan need not be returned.
                        let same = body["expect"].is_string() && c.document["computed"]["inputHash"] == body["expect"];
                        let hash = input_hash(&c.document);
                        let doc = if same { Value::Null } else { c.document };
                        json_reply(&stream, 200, json!({"ok": true, "document": doc, "hash": hash, "message": c.message, "warnings": c.warnings, "runtime": rt, "history": hist_state(&file, l)}));
                    }
                    Err(d) => json_reply(&stream, 422, json!({"ok": false, "diagnostics": d.iter().map(|x| diag_json(x, l)).collect::<Vec<_>>()})),
                }
            }
            // History: list, saved version (to compare), restore and naming.
            ("GET", "/api/history") => {
                let h = hitos_runtime::history::History::open(Path::new(&file), l);
                let (entries, backups) = h.map(|h| (h.list(), h.backups().into_iter().map(|x| x.0).collect::<Vec<_>>())).unwrap_or_default();
                json_reply(&stream, 200, json!({"entries": entries, "backups": backups}))
            }
            ("GET", "/api/history/doc") => {
                let q = |k: &str| req.path.split_once('?').and_then(|(_, q)| q.split('&').find_map(|kv| kv.strip_prefix(k)?.strip_prefix('=')).map(String::from));
                let b = json!({"n": q("n"), "which": q("which"), "backup": q("backup")});
                match stored(&file, &b, l).and_then(|d| schedule_document(&d, Options::default()).map(|x| x.0).map_err(|_| tr_in(l, &msg!("cli.serve.not_found")))) {
                    Ok(d) => json_reply(&stream, 200, json!({"ok": true, "document": d})),
                    Err(e) => json_reply(&stream, 422, json!({"ok": false, "error": e})),
                }
            }
            ("POST", "/api/history/restore") => {
                if !editable {
                    read_only(&stream);
                    continue;
                }
                let label = match body["backup"].as_str() {
                    Some(d) => tr_in(l, &msg!("cli.history.restored_backup", day = d)),
                    None => tr_in(l, &msg!("cli.history.restored", n = body["n"].as_u64().unwrap_or(0))),
                };
                match stored(&file, &body, l).and_then(|d| restore(&file, d, &by, &label, l)) {
                    Ok(doc) => {
                        println!("{label}");
                        json_reply(&stream, 200, json!({"ok": true, "document": doc, "message": label, "history": hist_state(&file, l)}))
                    }
                    Err(e) => json_reply(&stream, 422, json!({"ok": false, "error": e})),
                }
            }
            ("POST", "/api/history/name") => {
                let r = hitos_runtime::history::History::open(Path::new(&file), l).and_then(|h| h.set_name(body["n"].as_u64().unwrap_or(0), body["name"].as_str().unwrap_or("")));
                match r {
                    Ok(()) => json_reply(&stream, 200, json!({"ok": true})),
                    Err(e) => json_reply(&stream, 422, json!({"ok": false, "error": e})),
                }
            }
            // Rules (triggers) and connectors from the browser.
            ("GET", "/api/triggers") => json_reply(&stream, 200, triggers_json(&file, &cached(&file), l)),
            ("POST", "/api/triggers/state") => {
                let doc = cached(&file);
                let state = if body["state"] == "active" { "active" } else { "paused" };
                let r = hitos_runtime::Runtime::open(Path::new(&file), &doc, None).and_then(|rt| rt.set_trigger(&doc, body["id"].as_str().unwrap_or(""), state, &by));
                match r {
                    Ok(()) => json_reply(&stream, 200, json!({"ok": true, "rules": triggers_json(&file, &doc, l)})),
                    Err(e) => json_reply(&stream, 422, json!({"ok": false, "error": e})),
                }
            }
            ("POST", p @ ("/api/triggers/add" | "/api/triggers/remove")) => {
                if !editable {
                    read_only(&stream);
                    continue;
                }
                let doc = cached(&file);
                let r: Result<(Vec<Value>, String), String> = if p == "/api/triggers/remove" {
                    let id = body["id"].as_str().unwrap_or("");
                    Ok((vec![hitos_core::ops::op("remove", &format!("/triggers/{}", hitos_core::ops::esc(id)), None)], tr_in(l, &msg!("cli.label.trigger_removed", id = id))))
                } else {
                    let actions: Vec<(String, String)> = body["actions"].as_array().into_iter().flatten().filter_map(|a| Some((a[0].as_str()?.to_string(), a[1].as_str()?.to_string()))).collect();
                    let r = hitos_core::edit::Recipe {
                        name: body["recipe"].as_str().unwrap_or(""),
                        task: body["task"].as_str().filter(|s| !s.is_empty()),
                        class: body["class"].as_str().filter(|s| !s.is_empty()),
                        days: body["days"].as_f64(),
                        to: body["to"].as_str().filter(|s| !s.is_empty()),
                        actions: actions.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect(),
                    };
                    hitos_core::edit::recipe_all(&doc, &r, l).map_err(|e| tr_in(l, &e)).map(|ts| {
                        let ids: Vec<String> = ts.iter().map(|t| t["id"].as_str().unwrap_or("").to_string()).collect();
                        (ts.into_iter().map(|t| hitos_core::ops::op("add", "/triggers/-", Some(t))).collect(), tr_in(l, &msg!("cli.label.trigger_added", id = ids.join(", "), file = &file)))
                    })
                };
                match r.and_then(|(ops, label)| try_commit(&file, &doc, &ops, &label, &by, false, l).map_err(|d| d.iter().map(|x| tr_in(l, &x.msg)).collect::<Vec<_>>().join("\n"))) {
                    Ok(c) => json_reply(&stream, 200, json!({"ok": true, "document": c.document, "message": c.message, "rules": triggers_json(&file, &c.document, l), "history": hist_state(&file, l)})),
                    Err(e) => json_reply(&stream, 422, json!({"ok": false, "error": e})),
                }
            }
            ("POST", "/api/runs/decide") => {
                let doc = cached(&file);
                let r = hitos_runtime::Runtime::open(Path::new(&file), &doc, None).and_then(|rt| rt.decide(body["id"].as_str().unwrap_or(""), body["approve"] == true, &by));
                match r {
                    Ok(_) => json_reply(&stream, 200, json!({"ok": true, "rules": triggers_json(&file, &doc, l)})),
                    Err(e) => json_reply(&stream, 422, json!({"ok": false, "error": e})),
                }
            }
            ("POST", "/api/connectors") => {
                let doc = cached(&file);
                match set_connector(&file, &doc, body["alias"].as_str().unwrap_or(""), &body["config"], l) {
                    Ok(()) => json_reply(&stream, 200, json!({"ok": true, "rules": triggers_json(&file, &doc, l)})),
                    Err(e) => json_reply(&stream, 422, json!({"ok": false, "error": e})),
                }
            }
            // AI: proposal inbox, asking an agent and deciding. The agent never writes to the plan.
            ("GET", "/api/ai") => {
                let doc = cached(&file);
                let v = hitos_runtime::Runtime::open(Path::new(&file), &doc, None).map(|rt| {
                    let mut ps = rt.proposals();
                    ps.reverse();
                    ps.truncate(50);
                    json!({"proposals": ps, "agents": rt.agent_list()})
                });
                match v {
                    Ok(v) => json_reply(&stream, 200, v),
                    Err(e) => json_reply(&stream, 422, json!({"ok": false, "error": e})),
                }
            }
            // Connecting an AI is this user's setting on this computer, not a change to the plan.
            ("POST", p @ ("/api/ai/connect" | "/api/ai/test" | "/api/ai/models")) => {
                let (file, doc, p) = (file.clone(), cached(&file), p.to_string());
                // The provider may take a few seconds to answer: in another thread, like asking.
                std::thread::spawn(move || {
                    let key = body["key"].as_str();
                    let r = match p.as_str() {
                        "/api/ai/connect" => connect_ai(body["alias"].as_str().unwrap_or("").trim(), &body["config"], key, l).map(|m| json!({"ok": true, "message": m})),
                        "/api/ai/models" => hitos_runtime::agents::models(&body["config"], key).map(|m| json!({"ok": true, "models": m.unwrap_or_default()})).map_err(|e| tr_in(l, &e)),
                        _ => hitos_runtime::Runtime::open(Path::new(&file), &doc, None).and_then(|mut rt| {
                            rt.lang = l;
                            rt.check_agent(body["alias"].as_str().unwrap_or(""))
                        }).map(|m| json!({"ok": true, "message": m})),
                    };
                    match r {
                        Ok(v) => json_reply(&stream, 200, v),
                        Err(e) => json_reply(&stream, 422, json!({"ok": false, "error": e})),
                    }
                });
                continue;
            }
            ("POST", "/api/ai/disconnect") => match disconnect_ai(body["alias"].as_str().unwrap_or("")) {
                Ok(()) => json_reply(&stream, 200, json!({"ok": true})),
                Err(e) => json_reply(&stream, 422, json!({"ok": false, "error": e})),
            },
            ("POST", "/api/ai/ask") => {
                // A model may take a while: the answer comes from another thread and the viewer keeps working.
                let (file, doc) = (file.clone(), cached(&file));
                std::thread::spawn(move || {
                    let r = hitos_runtime::Runtime::open(Path::new(&file), &doc, None).and_then(|mut rt| {
                        rt.lang = l;
                        rt.ask(&doc, body["alias"].as_str().unwrap_or(""), body["instruction"].as_str().unwrap_or(""), body["role"].as_str())
                    });
                    match r {
                        Ok(v) => json_reply(&stream, 200, json!({"ok": true, "result": v})),
                        Err(e) => json_reply(&stream, 422, json!({"ok": false, "error": e})),
                    }
                });
                continue;
            }
            ("POST", p @ ("/api/ai/accept" | "/api/ai/reject")) => {
                if !editable {
                    read_only(&stream);
                    continue;
                }
                let doc = cached(&file);
                let r = hitos_runtime::Runtime::open(Path::new(&file), &doc, None).and_then(|mut rt| {
                    rt.lang = l;
                    let mut p0 = rt.proposal(body["id"].as_str().unwrap_or(""))?;
                    if !matches!(p0["status"].as_str(), Some("pending" | "invalid")) {
                        return Err(tr_in(l, &msg!("cli.agents.already", id = p0["id"].as_str().unwrap_or(""), status = p0["status"].as_str().unwrap_or(""))));
                    }
                    let now = hitos_runtime::iso(hitos_runtime::now_secs());
                    if p == "/api/ai/reject" {
                        p0["status"] = json!("rejected");
                        p0["decidedBy"] = json!(&by);
                        p0["decidedAt"] = json!(now);
                        if let Some(r) = body["reason"].as_str().filter(|r| !r.is_empty()) {
                            p0["rejectReason"] = json!(r);
                        }
                        rt.save_proposal(&p0)?;
                        return Ok(json!({"ok": true}));
                    }
                    let ops_list = p0["ops"].as_array().cloned().unwrap_or_default();
                    let mut clean = doc.clone();
                    clean.as_object_mut().map(|o| o.shift_remove("computed"));
                    // If the plan changed since the proposal, the effect is recalculated before applying.
                    let mut imp = p0["impact"].clone();
                    if imp["planHash"] != json!(input_hash(&clean)) {
                        imp = hitos_runtime::agents::impact(&doc, &ops_list, l);
                    }
                    if imp["valid"] != true {
                        p0["status"] = json!("invalid");
                        p0["reason"] = imp["error"].clone();
                        p0["impact"] = imp.clone();
                        rt.save_proposal(&p0)?;
                        return Err(tr_in(l, &msg!("cli.agents.cannot_apply", error = imp["error"].as_str().unwrap_or(""))));
                    }
                    let label = tr_in(l, &msg!("cli.label.proposal", id = p0["id"].as_str().unwrap_or(""), title = p0["title"].as_str().unwrap_or("")));
                    let c = try_commit(&file, &doc, &ops_list, &label, &by, false, l).map_err(|d| d.iter().map(|x| tr_in(l, &x.msg)).collect::<Vec<_>>().join("; "))?;
                    p0["status"] = json!("accepted");
                    p0["decidedBy"] = json!(&by);
                    p0["decidedAt"] = json!(now);
                    p0["appliedImpact"] = imp;
                    rt.save_proposal(&p0)?;
                    println!("{}", c.message);
                    Ok(json!({"ok": true, "document": c.document, "message": c.message, "history": hist_state(&file, l)}))
                });
                match r {
                    Ok(v) => json_reply(&stream, 200, v),
                    Err(e) => json_reply(&stream, 422, json!({"ok": false, "error": e})),
                }
            }
            ("POST", p @ ("/api/undo" | "/api/redo")) => {
                let h = match hitos_runtime::history::History::open(Path::new(&file), l) {
                    Ok(h) => h,
                    Err(e) => {
                        json_reply(&stream, 422, json!({"ok": false, "error": e}));
                        continue;
                    }
                };
                let mut clean = cached(&file);
                clean.as_object_mut().map(|o| o.shift_remove("computed"));
                let r = if p == "/api/undo" { h.undo(&clean, false) } else { h.redo(&clean, false) };
                match r.and_then(|(doc, label)| schedule_document(&doc, Options::default()).map(|x| (x.0, label)).map_err(|d| d.iter().map(|x| format!("[{}] {}", x.code, tr_in(l, &x.msg))).collect::<Vec<_>>().join("\n"))) {
                    Ok((doc, label)) => {
                        if let Err(e) = crate::write_atomic(&file, serde_json::to_string_pretty(&doc).unwrap() + "\n") {
                            json_reply(&stream, 422, json!({"ok": false, "error": e.to_string()}));
                            continue;
                        }
                        let msg = tr_in(l, &if p == "/api/undo" { msg!("cli.history.undone", label = label) } else { msg!("cli.history.redone", label = label) });
                        println!("{msg}");
                        let rt = runtime_pass(&file, &doc, args, l);
                        json_reply(&stream, 200, json!({"ok": true, "document": doc, "message": msg, "runtime": rt, "history": hist_state(&file, l)}));
                    }
                    Err(e) => json_reply(&stream, 422, json!({"ok": false, "error": e})),
                }
            }
            _ => respond(&stream, 404, "text/plain; charset=utf-8", tr_in(l, &msg!("cli.serve.not_found")).as_bytes()),
        }
    }
}
