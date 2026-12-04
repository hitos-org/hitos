// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Hitos CLI. Exit: 0 ok, 1 errors in the plan, 2 usage error, 3 system error.
//! Texts come out in English, Spanish or German (`--lang`, `HITOS_LANG` or the system language).

use hitos_core::calendar::{format_instant, parse_duration};
use hitos_core::mspdi::import_mspdi;
use hitos_core::schedule::Driver;
use hitos_core::{input_hash, parse_plan, schedule, Diagnostic, Lang, Msg, Options, Schedule};
use serde_json::{json, Value};
use std::process::exit;

/// `tx!(key, name = value)`: catalog text in the CLI language.
macro_rules! tx {
    ($($t:tt)*) => { $crate::lang::tr(&hitos_core::msg!($($t)*)) };
}

mod catalog;
mod cmd_agents;
mod cmd_edit;
mod cmd_import;
mod cmd_multi;
mod cmd_portfolio;
mod cmd_query;
mod cmd_refs;
mod cmd_review;
mod lang;
mod help;
mod home;
mod presence;
mod requests;
mod serve;
mod upgrade;

use lang::lang;

const VIEWER: &str = include_str!("../../../viewer/viewer.html");

/// Full help: the general one and each command group's, in the CLI language.
fn usage() -> String {
    ["cli.usage.main", "cli.usage.edit", "cli.usage.import", "cli.usage.multi", "cli.usage.portfolio", "cli.usage.agents", "cli.usage.query", "cli.usage.costs", "cli.usage.week"]
        .iter()
        .map(|k| lang::tr(&Msg::new(k)))
        .collect::<Vec<_>>()
        .join("\n")
}

fn fail(code: i32, msg: &str) -> ! {
    eprintln!("{msg}");
    exit(code)
}

/// `fail` with a translatable message (from the CLI, the runtime or the core).
fn failm(code: i32, m: &Msg) -> ! {
    fail(code, &lang::tr(m))
}

/// Writes to `<file>.tmp` and renames it: whoever reads at the same time (another `hitos serve`, the start screen,
/// OneDrive) sees the whole file, old or new, never a half-written one.
/// Started by `hitosw` (no console window): nobody can close a window, so the servers quit on their
/// own once no browser tab uses them.
pub(crate) fn windowless() -> bool {
    std::env::var_os("HITOS_NO_WINDOW").is_some_and(|v| !v.is_empty())
}

pub(crate) fn write_atomic(path: impl AsRef<std::path::Path>, data: impl AsRef<[u8]>) -> std::io::Result<()> {
    let p = path.as_ref();
    let mut t = p.as_os_str().to_owned();
    t.push(".tmp");
    let tmp = std::path::PathBuf::from(t);
    std::fs::write(&tmp, data.as_ref())?;
    // On Windows another program (OneDrive, an antivirus) may hold the file open for a moment.
    for _ in 0..20 {
        if std::fs::rename(&tmp, p).is_ok() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let r = std::fs::write(p, data.as_ref());
    let _ = std::fs::remove_file(&tmp);
    r
}

fn load(path: &str) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| fail(3, &tx!("cli.err.read", path = path, error = e)));
    serde_json::from_str(&text).unwrap_or_else(|e| {
        print_diags(&[Diagnostic::error("HIT-S001", "", hitos_core::msg!("cli.err.invalid_json", error = e))]);
        exit(1)
    })
}

/// Message of a diagnostic in the CLI language.
fn diag_text(d: &Diagnostic) -> String {
    lang::tr(&d.msg)
}

/// Diagnostic as JSON, with the message in `l`.
fn diag_json(d: &Diagnostic, l: Lang) -> Value {
    json!({"code": d.code, "severity": d.severity, "path": d.path, "message": lang::tr_in(l, &d.msg)})
}

fn severity(s: &str) -> String {
    match s {
        "error" => tx!("cli.sev.error"),
        "warning" => tx!("cli.sev.warning"),
        o => o.to_string(),
    }
}

fn print_diags(d: &[Diagnostic]) {
    for x in d {
        eprintln!("{} [{}] {} {}", severity(x.severity), x.code, x.path, diag_text(x));
    }
}

/// Scheduling options given on the command line (§7.1): `--progress retained|override` and
/// `--critical-slack <duration>`. Non-default ones are recorded in `computed.options`.
static SCHED_ARGS: std::sync::OnceLock<(bool, Option<String>)> = std::sync::OnceLock::new();

fn sched_args(args: &[String]) -> (bool, Option<String>) {
    let over = match opt(args, "--avance").map(String::as_str) {
        None | Some("retained") => false,
        Some("override") => true,
        Some(o) => fail(2, &tx!("cli.err.bad_progress_mode", value = o)),
    };
    (over, opt(args, "--holgura-critica").cloned())
}

/// Options for a plan: the critical slack is read in the project calendar's days.
fn sched_options(plan: &hitos_core::model::Plan) -> Options {
    let (over, slack) = SCHED_ARGS.get().cloned().unwrap_or_default();
    let mpd = plan.calendars.get(&plan.calendar).map_or(480, |c| c.minutes_per_day);
    let critical_slack = slack.map_or(0, |s| parse_duration(&s, mpd).unwrap_or_else(|| fail(2, &tx!("cli.err.bad_critical_slack", value = s))));
    Options { override_progress: over, critical_slack }
}

fn run(doc: &Value) -> (Schedule, Vec<Diagnostic>) {
    let (plan, mut d) = parse_plan(&hitos_core::reference::calculable(doc));
    let Some(plan) = plan else {
        print_diags(&d);
        exit(1)
    };
    let opts = sched_options(&plan);
    match schedule(plan, opts) {
        Ok(s) => {
            d.extend(s.diagnostics.clone());
            (s, d)
        }
        Err(e) => {
            print_diags(&e);
            exit(1)
        }
    }
}

/// Number with the language's decimal comma or point.
fn decimal(text: String) -> String {
    match lang() {
        Lang::Es | Lang::De => text.replace('.', ","),
        _ => text,
    }
}

fn days(s: &Schedule, id: &str, minutes: i64) -> String {
    let it = s.plan.items.iter().find(|i| i.id == id).unwrap();
    let day = s.plan.calendars[&it.calendar].minutes_per_day.max(1);
    tx!("cli.unit.days", n = decimal(format!("{:.2}", minutes as f64 / day as f64)))
}

/// What drives an item's start, in language `l`.
fn driver_text_in(l: Lang, s: &Schedule, d: &Driver) -> String {
    let m = match d {
        Driver::ProjectStart => hitos_core::msg!("cli.driver.project_start"),
        Driver::StatusDate => hitos_core::msg!("cli.driver.status_date"),
        Driver::Actual => hitos_core::msg!("cli.driver.actual"),
        Driver::Leveling => hitos_core::msg!("cli.driver.leveling"),
        Driver::Constraint(c) => hitos_core::msg!("cli.driver.constraint", name = hitos_core::edit::constraint_name(c.as_str(), l)),
        Driver::Link(i) => {
            let l = &s.plan.links[*i];
            hitos_core::msg!("cli.driver.link", kind = l.kind.as_str(), from = l.from.clone())
        }
    };
    lang::tr_in(l, &m)
}

fn driver_text(s: &Schedule, d: &Driver) -> String {
    driver_text_in(lang(), s, d)
}

fn opt<'a>(args: &'a [String], name: &str) -> Option<&'a String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1))
}

fn replace_once(html: String, from: &str, to: &str) -> String {
    if !html.contains(from) {
        fail(3, &tx!("cli.err.template_marker", marker = from));
    }
    html.replacen(from, to, 1)
}

fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(bytes.len() * 4 / 3 + 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        o.push(T[(n >> 18) as usize & 63] as char);
        o.push(T[(n >> 12) as usize & 63] as char);
        o.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        o.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    o
}

fn export_html(doc: &Value, args: &[String]) -> String {
    // With references (§5.5), the computed result already includes the other plans (maybe just read): keep it.
    if hitos_core::reference::uses_references(doc) {
        if doc["computed"]["references"].is_array() {
            return page_html(doc, args);
        }
        let out = hitos_core::schedule_document(doc, Options::default()).unwrap_or_else(|d| {
            print_diags(&d);
            exit(1)
        });
        return page_html(&out.0, args);
    }
    let (s, _) = run(doc);
    let mut out = doc.clone();
    let mut computed = s.to_computed(doc);
    // Which engine calculated the plan before (the viewer warns when it is newer than this one).
    let read = doc["computed"]["readEngine"].as_str().or(doc["computed"]["engine"].as_str().filter(|e| *e != hitos_core::ENGINE));
    if let Some(e) = read {
        computed["readEngine"] = json!(e);
    }
    out.as_object_mut().unwrap().insert("computed".into(), computed);
    page_html(&out, args)
}

/// Standalone viewer with an already scheduled document (not recalculated: `hitos share` leaves `computed` without costs).
fn page_html(out: &Value, args: &[String]) -> String {
    let out = out.clone();
    // Keeps the content from closing the <script> tag that contains it.
    let data = out.to_string().replace('<', "\\u003c");
    let artifact = args.iter().any(|a| a == "--artifact");
    let mut html = replace_once(VIEWER.to_string(), "/*HITOS_DATA*/null", &data);
    // `--before` arrives here as `--antes` (normalized alias).
    if let Some(b) = opt(args, "--antes") {
        let events = hitos_core::events::detect(&load(b), &out).unwrap_or_else(|e| {
            print_diags(&e);
            exit(1)
        });
        let acts = hitos_core::triggers::simulate(&out, &events, lang());
        let label = std::path::Path::new(b).file_name().map_or(b.clone(), |n| n.to_string_lossy().into_owned());
        let ch = json!({"before": label, "events": events, "activations": acts}).to_string().replace('<', "\\u003c");
        html = replace_once(html, "/*HITOS_CHANGES*/null", &ch);
    }
    if let Some(p) = opt(args, "--wasm") {
        let w = std::fs::read(p).unwrap_or_else(|e| fail(3, &tx!("cli.err.read", path = p, error = e)));
        html = replace_once(html, "/*HITOS_WASM*/\"\"", &format!("\"{}\"", base64(&w)));
    }
    if artifact {
        return html;
    }
    html = replace_once(html, "/*HITOS_STANDALONE*/false", "true");
    // The standalone file loads nothing from the network.
    if let (Some(a), Some(b)) = (html.find("<!--FONTS-->"), html.find("<!--/FONTS-->")) {
        html.replace_range(a..b + "<!--/FONTS-->".len(), "");
    }
    format!("<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"></head><body>{html}</body></html>", lang().code())
}

/// State of a trigger or a run, for display.
fn state_text(s: &str) -> String {
    match s {
        "active" => tx!("cli.state.active"),
        "paused" => tx!("cli.state.paused"),
        "draft" => tx!("cli.state.draft"),
        "pending" => tx!("cli.state.pending"),
        "awaiting_approval" => tx!("cli.state.awaiting_approval"),
        "succeeded" => tx!("cli.state.succeeded"),
        "failed" => tx!("cli.state.failed"),
        "rejected" => tx!("cli.state.rejected"),
        "blocked" => tx!("cli.state.blocked"),
        "skipped" => tx!("cli.state.skipped"),
        "accepted" => tx!("cli.state.accepted"),
        "invalid" => tx!("cli.state.invalid"),
        "running" => tx!("cli.state.running"),
        o => o.to_string(),
    }
}

/// Subject of an event: the item id or "project".
fn subject(v: &Value) -> String {
    v.as_str().map_or_else(|| tx!("cli.word.project"), String::from)
}

fn main() {
    let mut raw: Vec<String> = std::env::args().skip(1).collect();
    let flag = lang::take_lang(&mut raw);
    let env = std::env::var("HITOS_LANG").ok();
    lang::set(lang::choose(flag.as_deref(), env.as_deref(), &lang::system_locales()));
    if let Some(f) = flag.as_deref().filter(|f| Lang::parse(f).is_none()) {
        eprintln!("{}", tx!("cli.err.unknown_lang", lang = f));
    }
    let args = lang::normalize(raw);
    let _ = SCHED_ARGS.set(sched_args(&args));
    // The MCP `query` tool uses the CLI's SQL engine.
    let _ = hitos_runtime::agents::QUERY.set(cmd_query::query_json);
    let as_json = args.iter().any(|a| a == "--json");
    let first = args.first().map(String::as_str).unwrap_or("");
    // Double-click on the executable or `hitos start`: the start screen, without commands.
    if matches!(first, "start" | "inicio") || (first.is_empty() && home::double_clicked()) {
        upgrade::check();
        home::run(&args);
        return;
    }
    // After installing a new version (the installer runs it), or by hand.
    if matches!(first, "upgrade" | "actualizar") {
        upgrade::command();
        return;
    }
    // Is there a newer version on hitos.org? Only when asked.
    if first == "check-updates" {
        upgrade::check_command();
        return;
    }
    if matches!(first, "" | "help" | "--help" | "-h" | "ayuda" | "hilfe") {
        println!("{}", usage());
        return;
    }
    for handled in [cmd_edit::dispatch, cmd_import::dispatch, cmd_multi::dispatch, cmd_portfolio::dispatch, cmd_refs::dispatch, cmd_agents::dispatch, cmd_query::dispatch, cmd_review::dispatch] {
        if handled(first, &args) {
            return;
        }
    }
    let (Some(cmd), Some(file)) = (args.first(), args.get(1)) else {
        fail(2, &usage())
    };
    if cmd == "trigger" && args.get(1).map(String::as_str) == Some("test") {
        trigger_test(&args, as_json);
        return;
    }
    if cmd == "trigger" {
        let (Some(sub), Some(file)) = (args.get(1), args.get(2)) else { fail(2, &usage()) };
        let doc = load(file);
        let rt = runtime(file, &doc, &args);
        match sub.as_str() {
            "list" => {
                for t in rt.triggers(&doc) {
                    println!("{:<12} {:<9} {:<30} {}", t.id, state_text(t.state), t.event, t.note);
                }
            }
            "activate" | "pause" => {
                let Some(id) = args.get(3).filter(|a| !a.starts_with('-')) else { fail(2, &usage()) };
                let state = if sub == "activate" { "active" } else { "paused" };
                rt.set_trigger(&doc, id, state, &who(&args)).unwrap_or_else(|e| fail(1, &e));
                println!("{id}: {}", state_text(state));
            }
            _ => fail(2, &usage()),
        }
        return;
    }
    if cmd == "convert" {
        convert(file, &args, as_json);
        return;
    }
    let doc = load(file);
    if doc.get("subprojects").is_some() && doc.get("items").is_none() {
        fail(2, &tx!("cli.main.is_program", file = file));
    }
    match cmd.as_str() {
        "validate" => {
            let d = if hitos_core::reference::uses_references(&doc) {
                // With references, the scheduling warnings (broken links, late deliveries) come with it.
                hitos_core::schedule_document(&doc, Options::default()).map_or_else(|e| e, |x| x.1)
            } else {
                let (plan, mut d) = parse_plan(&doc);
                if let Some(p) = plan {
                    match schedule(p, Options::default()) {
                        Ok(s) => d.extend(s.diagnostics),
                        Err(e) => d.extend(e),
                    }
                }
                d
            };
            let bad = d.iter().any(Diagnostic::is_error);
            if as_json {
                println!("{}", json!({"valid": !bad, "inputHash": input_hash(&doc),
                    "diagnostics": d.iter().map(|x| diag_json(x, lang())).collect::<Vec<_>>()}));
            } else {
                print_diags(&d);
                println!("{}", if bad { tx!("cli.main.invalid_plan") } else { tx!("cli.main.valid_plan") });
            }
            exit(bad as i32)
        }
        "schedule" => {
            let (s, d) = run(&doc);
            print_diags(&d);
            let out = if hitos_core::reference::uses_references(&doc) {
                // With references, `computed` also describes the other plans (§5.5).
                hitos_core::schedule_document(&doc, Options::default()).map_or_else(|_| doc.clone(), |x| x.0)
            } else {
                let mut out = doc.clone();
                out.as_object_mut().unwrap().insert("computed".into(), s.to_computed(&doc));
                out
            };
            let text = serde_json::to_string_pretty(&out).unwrap();
            let target = opt(&args, "-o").unwrap_or(file);
            std::fs::write(target, text + "\n").unwrap_or_else(|e| fail(3, &tx!("cli.err.write", path = target, error = e)));
            if as_json {
                println!("{}", json!({"finish": format_instant(s.finish), "criticalPath": s.critical, "output": target}));
            } else {
                println!("{}", tx!("cli.main.plan_finish", finish = format_instant(s.finish)));
                println!("{}", tx!("cli.main.critical_path", path = s.critical.join(" → ")));
            }
        }
        "explain" => {
            let Some(id) = args.get(2).filter(|a| !a.starts_with('-')) else { fail(2, &usage()) };
            let (s, _) = run(&doc);
            let Some(n) = s.nodes.get(id) else { fail(1, &tx!("cli.main.not_computed", id = id)) };
            if as_json {
                println!("{}", json!({"id": id, "start": format_instant(n.es), "finish": format_instant(n.ef),
                    "totalSlackMinutes": n.total, "freeSlackMinutes": n.free, "driver": driver_text(&s, &n.driver)}));
            } else {
                println!("{id}: {} → {}", format_instant(n.es), format_instant(n.ef));
                println!("{}", tx!("cli.main.driven_by", driver = driver_text(&s, &n.driver)));
                println!("{}", tx!("cli.main.slack", total = days(&s, id, n.total), free = days(&s, id, n.free)));
            }
        }
        "impact" => {
            let Some(id) = args.get(2).filter(|a| !a.starts_with('-')) else { fail(2, &usage()) };
            let Some(delay) = opt(&args, "--delay") else { fail(2, &usage()) };
            let (base, _) = run(&doc);
            let Some(it) = base.plan.items.iter().find(|i| i.id == *id && i.duration > 0) else {
                fail(1, &tx!("cli.main.not_task_with_duration", id = id))
            };
            let mpd = base.plan.calendars[&it.calendar].minutes_per_day;
            let Some(extra) = parse_duration(delay, mpd) else { fail(2, &tx!("cli.main.invalid_delay", delay = delay)) };
            let mut plan = base.plan.clone();
            plan.items.iter_mut().find(|i| i.id == *id).unwrap().duration += extra;
            let changed = schedule(plan, base.opt).unwrap_or_else(|e| {
                print_diags(&e);
                exit(1)
            });
            let mut rows = vec![];
            for (k, n) in &changed.nodes {
                let o = &base.nodes[k];
                if (n.es, n.ef, n.total) != (o.es, o.ef, o.total) {
                    rows.push((k.clone(), o, n));
                }
            }
            if as_json {
                let list: Vec<Value> = rows.iter().map(|(k, o, n)| json!({"id": k,
                    "finishBefore": format_instant(o.ef), "finishAfter": format_instant(n.ef),
                    "slackBefore": o.total, "slackAfter": n.total})).collect();
                println!("{}", json!({"finishBefore": format_instant(base.finish), "finishAfter": format_instant(changed.finish), "changes": list}));
            } else {
                println!("{}", tx!("cli.main.plan_finish", finish = format!("{} → {}", format_instant(base.finish), format_instant(changed.finish))));
                for (k, o, n) in &rows {
                    println!("{}", tx!("cli.main.impact_row", id = k, before = format_instant(o.ef), after = format_instant(n.ef),
                        slack_before = days(&changed, k, o.total), slack_after = days(&changed, k, n.total)));
                }
            }
        }
        "events" => {
            let Some(other) = args.get(2).filter(|a| !a.starts_with('-')) else { fail(2, &usage()) };
            let ev = hitos_core::events::detect(&doc, &load(other)).unwrap_or_else(|e| {
                print_diags(&e);
                exit(1)
            });
            if as_json {
                println!("{}", serde_json::to_string_pretty(&ev).unwrap());
            } else {
                println!("{}", tx!("cli.main.n_events", n = ev.len()));
                for e in &ev {
                    let d = &e["data"];
                    let what = match (d["before"].as_str(), d["after"].as_str()) {
                        (Some(a), Some(b)) => format!("{a} → {b}"),
                        _ => d.as_object().map(|o| o.iter().filter(|(k, _)| *k != "item" && *k != "deltaDays")
                            .map(|(k, v)| format!("{k}={}", v.as_str().map_or(v.to_string(), String::from))).collect::<Vec<_>>().join(" ")).unwrap_or_default(),
                    };
                    let delta = d["deltaDays"].as_f64().map_or(String::new(), |x| format!(" ({})", tx!("cli.unit.days", n = decimal(format!("{x:+}")))));
                    let name = d["item"]["name"].as_str().map_or(String::new(), |n| format!(" {n}"));
                    println!("{} {}{name}: {what}{delta}", e["type"].as_str().unwrap(), subject(&e["subject"]));
                }
            }
        }
        "run" => {
            let rt = runtime(file, &doc, &args);
            let dry = args.iter().any(|a| a == "--dry-run");
            let p = rt.pass(&doc, dry, args.iter().any(|a| a == "--retry-now")).unwrap_or_else(|e| fail(1, &e));
            if dry {
                println!("{}", tx!("cli.main.run_dry"));
            }
            if !p.initialized {
                println!("{}", tx!("cli.main.run_new_events", n = p.events));
            }
            for l in &p.lines {
                println!("{l}");
            }
            let open: Vec<Value> = rt.runs().into_iter().filter(|r| r["status"] == "awaiting_approval").collect();
            for r in &open {
                println!("{}", tx!("cli.main.awaiting_approval", id = short_id(r), trigger = r["trigger"].as_str().unwrap_or(""), file = file));
            }
        }
        "runs" => {
            let rt = runtime(file, &doc, &args);
            let runs = rt.runs();
            if as_json {
                println!("{}", serde_json::to_string_pretty(&runs).unwrap());
            } else {
                for r in &runs {
                    let ev = &r["event"];
                    println!("{} {:<17} {:<10} {} {}{}", short_id(r), state_text(r["status"].as_str().unwrap_or("")), r["trigger"].as_str().unwrap_or(""),
                        ev["type"].as_str().unwrap_or(""), subject(&ev["subject"]),
                        r["lastError"].as_str().filter(|_| r["status"] != "succeeded").map_or(String::new(), |e| format!(" · {e}")));
                }
            }
        }
        "approve" | "reject" => {
            let Some(run) = args.get(2).filter(|a| !a.starts_with('-')) else { fail(2, &usage()) };
            let rt = runtime(file, &doc, &args);
            let id = rt.decide(run, cmd == "approve", &who(&args)).unwrap_or_else(|e| fail(1, &e));
            println!("{}: {}", &id[..12.min(id.len())], if cmd == "approve" { tx!("cli.main.approved") } else { tx!("cli.main.rejected") });
        }
        "compare" => compare(&doc, args.iter().any(|a| a == "--todo"), as_json),
        "share" => share(file, &doc, &args, as_json),
        "export-html" => {
            let Some(target) = opt(&args, "-o") else { fail(2, &usage()) };
            let html = export_html(&doc, &args);
            std::fs::write(target, html).unwrap_or_else(|e| fail(3, &tx!("cli.err.write", path = target, error = e)));
            println!("{}", tx!("cli.main.html_written", path = target));
        }
        _ => fail(2, &usage()),
    }
}

/// `hitos share`: copy of the plan without the sensitive categories, as `.hitos` or as a standalone HTML viewer.
fn share(file: &str, doc: &Value, args: &[String], as_json: bool) {
    use hitos_core::share::{redact, ShareOptions};
    let Some(target) = opt(args, "-o") else { fail(2, &usage()) };
    let same = std::fs::canonicalize(file).ok().zip(std::fs::canonicalize(target).ok()).is_some_and(|(a, b)| a == b);
    if same || file == target {
        fail(2, &tx!("cli.share.same_file"));
    }
    let list = |k: &str| -> Vec<String> { opt(args, k).map(|v| v.split(',').map(String::from).collect()).unwrap_or_default() };
    let o = ShareOptions::adjusted(args.iter().any(|a| a == "--todo"), &list("--sin"), &list("--mantener")).unwrap_or_else(|e| failm(2, &e));
    let (out, report) = redact(doc, &o, lang()).unwrap_or_else(|d| {
        print_diags(&d);
        exit(1)
    });
    let text = if args.iter().any(|a| a == "--html") { page_html(&out, args) } else { serde_json::to_string_pretty(&out).unwrap() + "\n" };
    std::fs::write(target, text).unwrap_or_else(|e| fail(3, &tx!("cli.err.write", path = target, error = e)));
    if as_json {
        println!("{}", json!({"output": target, "without": o.without, "report": report}));
        return;
    }
    println!("{}", tx!("cli.share.written", path = target));
    for l in &report {
        println!("{l}");
    }
}

/// Translated name of what a conversion report counts (`tasks`, `links`…).
fn count_label(k: &str) -> String {
    let key = match k {
        "assignments" => "cli.count.assignments",
        "baselines" => "cli.count.baselines",
        "calendars" => "cli.count.calendars",
        "holidays" => "cli.count.holidays",
        "links" => "cli.count.links",
        "milestone" | "milestones" => "cli.count.milestones",
        "progress" => "cli.count.progress",
        "resources" => "cli.count.resources",
        "summary" | "summaries" => "cli.count.summaries",
        "task" | "tasks" => "cli.count.tasks",
        "triggers" => "cli.count.triggers",
        "views" => "cli.count.views",
        o => return o.to_string(),
    };
    lang::tr(&Msg::new(key))
}

/// Report of a conversion: what was carried over and what was lost or approximated.
pub(crate) fn print_report(target: &str, report: &hitos_core::mspdi::Report, as_json: bool, verb: &str) {
    if as_json {
        println!("{}", json!({"output": target, "report": report.to_json(lang())}));
        return;
    }
    let counts: Vec<String> = report.translated.iter().filter(|(_, v)| **v > 0).map(|(k, v)| format!("{} {v}", count_label(k))).collect();
    println!("{verb}: {target}\n{}", tx!("cli.report.translated", list = counts.join(", ")));
    print_notes(report, 5, false);
}

/// Losses and approximations of a report, with the first `max` items of each.
pub(crate) fn print_notes(report: &hitos_core::mspdi::Report, max: usize, to_stderr: bool) {
    let out = |s: String| if to_stderr { eprintln!("{s}") } else { println!("{s}") };
    for n in report.notes.values() {
        let label = if n.level == hitos_core::mspdi::Level::Lost { tx!("cli.report.lost") } else { tx!("cli.report.approx") };
        out(format!("{label} [{}] {} ({})", n.code, lang::tr(&Msg::new(n.key)), n.items.len()));
        for i in n.items.iter().take(max) {
            out(format!("    {i}"));
        }
        if n.items.len() > max && !to_stderr {
            out(format!("    {}", tx!("cli.report.and_more", n = n.items.len() - max)));
        }
    }
}

fn convert(file: &str, args: &[String], as_json: bool) {
    let Some(target) = opt(args, "-o") else { fail(2, &usage()) };
    let xml = std::fs::read_to_string(file).unwrap_or_else(|e| fail(3, &tx!("cli.err.read", path = file, error = e)));
    let (doc, report) = import_mspdi(&xml, lang()).unwrap_or_else(|e| failm(1, &e));
    let text = serde_json::to_string_pretty(&doc).unwrap();
    std::fs::write(target, text + "\n").unwrap_or_else(|e| fail(3, &tx!("cli.err.write", path = target, error = e)));
    if as_json {
        println!("{}", json!({"output": target, "report": report.to_json(lang())}));
        return;
    }
    let counts: Vec<String> = report.translated.iter().map(|(k, v)| format!("{} {v}", count_label(k))).collect();
    println!("{}: {target}\n{}", tx!("cli.report.converted"), tx!("cli.report.translated", list = counts.join(", ")));
    print_notes(&report, 5, false);
}

/// Compares the schedule with the dates MS Project saved in `extensions.msproject`.
fn compare(doc: &Value, all: bool, as_json: bool) {
    let (s, _) = run(doc);
    let cal = &s.plan.calendars[&s.plan.calendar];
    let day = cal.minutes_per_day.max(1) as f64;
    let at = |v: &Value| v.as_str().and_then(|t| hitos_core::calendar::parse_instant(t)).map(|x| x.0);
    let mut rows = vec![];
    let mut total = 0;
    for it in doc["items"].as_array().into_iter().flatten() {
        let msp = &it["extensions"]["msproject"];
        let (Some(id), Some(ms), Some(mf)) = (it["id"].as_str(), at(&msp["start"]), at(&msp["finish"])) else { continue };
        let (os, of, driver) = match (s.nodes.get(id), s.rollups.get(id)) {
            (Some(n), _) => (n.es, n.ef, driver_text(&s, &n.driver)),
            (None, Some(r)) => (r.0, r.1, tx!("cli.word.summary")),
            _ => continue,
        };
        total += 1;
        if (os, of) != (ms, mf) {
            let delta = cal.work_between(mf, of) as f64 / day;
            rows.push((id.to_string(), it["name"].as_str().unwrap_or("").to_string(), ms, mf, os, of, delta, driver));
        }
    }
    rows.sort_by_key(|r| (r.2, r.0.clone()));
    let msp_finish = doc["extensions"]["msproject"]["finish"].as_str().unwrap_or("?");
    if as_json {
        let list: Vec<Value> = rows.iter().map(|r| json!({"id": r.0, "name": r.1,
            "msproject": {"start": format_instant(r.2), "finish": format_instant(r.3)},
            "hitos": {"start": format_instant(r.4), "finish": format_instant(r.5)},
            "finishDeltaDays": r.6, "driver": r.7})).collect();
        println!("{}", json!({"compared": total, "equal": total - rows.len(),
            "finish": {"msproject": msp_finish, "hitos": format_instant(s.finish)}, "differences": list}));
        return;
    }
    println!("{}", tx!("cli.compare.finish", msp = msp_finish, hitos = format_instant(s.finish)));
    println!("{}", tx!("cli.compare.counts", total = total, equal = total - rows.len(), different = rows.len()));
    let shown = if all { rows.len() } else { rows.len().min(25) };
    for r in &rows[..shown] {
        println!("{} {}\n    MS Project {} → {} · Hitos {} → {} · {} · {}",
            r.0, r.1, format_instant(r.2), format_instant(r.3), format_instant(r.4), format_instant(r.5),
            tx!("cli.compare.finish_delta", delta = decimal(format!("{:+.2}", r.6))), r.7);
    }
    if shown < rows.len() {
        println!("{}", tx!("cli.compare.more", n = rows.len() - shown));
    }
}

/// `hitos trigger test`: detects the events between two states and simulates the new state's triggers.
fn trigger_test(args: &[String], as_json: bool) {
    let (Some("test"), Some(a), Some(b)) = (args.get(1).map(String::as_str), args.get(2), args.get(3)) else { fail(2, &usage()) };
    let after = load(b);
    let events = hitos_core::events::detect(&load(a), &after).unwrap_or_else(|e| {
        print_diags(&e);
        exit(1)
    });
    let acts = hitos_core::triggers::simulate(&after, &events, lang());
    if as_json {
        println!("{}", serde_json::to_string_pretty(&json!({"events": events.len(), "activations": acts})).unwrap());
        return;
    }
    let fired: Vec<&Value> = acts.iter().filter(|a| a["status"] != "skipped").collect();
    println!("{}", tx!("cli.ttest.summary", events = events.len(), fired = fired.len(), skipped = acts.len() - fired.len()));
    for a in fired {
        let state = match a["status"].as_str().unwrap_or("") {
            "awaiting_approval" => tx!("cli.ttest.needs_approval"),
            "pending" => tx!("cli.ttest.would_run"),
            "blocked" => tx!("cli.ttest.blocked", reason = a["reason"].as_str().unwrap_or("")),
            o => o.to_string(),
        };
        println!("\n{} ← {} {}: {state}", a["trigger"].as_str().unwrap_or(""), a["event"]["type"].as_str().unwrap_or(""), subject(&a["event"]["subject"]));
        for x in a["actions"].as_array().into_iter().flatten() {
            let risk = match x["risk"].as_str() {
                Some("low") => tx!("cli.risk.low"),
                Some("medium") => tx!("cli.risk.medium"),
                Some("high") => tx!("cli.risk.high"),
                _ => "?".into(),
            };
            println!("    {}", tx!("cli.ttest.action", action = x["action"].as_str().unwrap_or(""), connector = x["connector"].as_str().unwrap_or("?"), risk = risk));
            if !x["input"].is_null() {
                println!("      {}", x["input"]);
            }
        }
        println!("    {}", tx!("cli.ttest.idempotency", key = a["idempotencyKey"].as_str().unwrap_or("")));
    }
}

fn runtime(file: &str, doc: &Value, args: &[String]) -> hitos_runtime::Runtime {
    let state = opt(args, "--state").map(std::path::Path::new);
    let mut rt = hitos_runtime::Runtime::open(std::path::Path::new(file), doc, state).unwrap_or_else(|e| fail(3, &e));
    rt.lang = lang();
    rt
}

/// Who activates or approves: `--by`, or the system user.
pub(crate) fn who(args: &[String]) -> String {
    opt(args, "--by").cloned().or_else(presence::user_name).or_else(|| std::env::var("USERNAME").ok()).or_else(|| std::env::var("USER").ok()).unwrap_or_else(|| tx!("cli.word.unknown_user"))
}

fn short_id(r: &Value) -> &str {
    r["id"].as_str().map_or("", |s| s.get(..12).unwrap_or(s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogo_completo() {
        let errors = hitos_core::i18n::check_tables(&lang::all_tables());
        assert!(errors.is_empty(), "{}", errors.join("\n"));
    }

    #[test]
    fn claves_usadas_existen() {
        let missing = hitos_core::i18n::missing_keys_in_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src"), lang::cat());
        assert!(missing.is_empty(), "missing keys:\n{}", missing.join("\n"));
    }

    #[test]
    fn mensajes_por_idioma() {
        let m = hitos_core::msg!("cli.main.plan_finish", finish = "2027-03-10T17:00");
        assert_eq!(lang::tr_in(Lang::En, &m), "Plan finish: 2027-03-10T17:00");
        assert_eq!(lang::tr_in(Lang::Es, &m), "Fin del plan: 2027-03-10T17:00");
        assert_eq!(lang::tr_in(Lang::De, &m), "Projektende: 2027-03-10T17:00");
        let m = hitos_core::msg!("cli.driver.constraint", name = hitos_core::edit::constraint_name("SNET", Lang::De));
        assert_eq!(lang::tr_in(Lang::De, &m), "Einschränkung „Anfang nicht früher als“");
        // A core message is also translated with the CLI catalog.
        let m = hitos_core::msg!("diag.duplicate_id", id = "A");
        assert_eq!(lang::tr_in(Lang::De, &m), "Doppelte ID: A");
        for l in Lang::ALL {
            for k in ["cli.usage.main", "cli.usage.edit", "cli.usage.import", "cli.usage.multi", "cli.usage.portfolio", "cli.usage.agents", "cli.usage.query"] {
                assert!(!lang::tr_in(l, &Msg::new(k)).starts_with("cli."), "{k}");
            }
        }
    }

    #[test]
    fn ayuda_con_opciones_del_idioma() {
        let en = lang::tr_in(Lang::En, &Msg::new("cli.usage.edit"));
        let es = lang::tr_in(Lang::Es, &Msg::new("cli.usage.edit"));
        let de = lang::tr_in(Lang::De, &Msg::new("cli.usage.edit"));
        assert!(en.contains("--duration") && !en.contains("--duracion"));
        assert!(de.contains("--duration") && !de.contains("--duracion"));
        assert!(es.contains("--duracion"));
    }
}
