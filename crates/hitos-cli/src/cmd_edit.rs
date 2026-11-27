// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Editing: new, add, set, link, progress, resources, calendars, baselines, triggers, apply, undo.
//! Every change is a core transaction (`ops::apply`) and is recorded in the history.

use crate::lang::{lang, tr, tr_in};
use crate::{fail, failm, load, opt, print_diags, who};
use hitos_core::calendar::format_instant;
use hitos_core::edit::{self, Recipe};
use hitos_core::i18n::weekday_short;
use hitos_core::ops::{esc, op};
use hitos_core::{events, msg, ops, parse_plan, schedule, schedule_document, Diagnostic, Lang, Msg, Options, Schedule};
use serde_json::{json, Value};
use std::path::Path;

/// Applies a transaction to `file`: validates, recalculates, saves and records it in the history.
/// With `--dry-run` in `args` it only shows the result. Returns the new plan with `computed`.
pub(crate) fn commit(file: &str, before: &Value, ops_list: Vec<Value>, label: &str, args: &[String]) -> Value {
    let dry = args.iter().any(|a| a == "--dry-run");
    match try_commit(file, before, &ops_list, label, &who(args), dry, lang()) {
        Ok(c) => {
            for w in &c.warnings {
                eprintln!("{} {w}", tx!("cli.sev.warning"));
            }
            println!("{}{}", if dry { tx!("cli.edit.dry_run_prefix") } else { String::new() }, c.message);
            c.document
        }
        Err(d) => {
            print_diags(&d);
            fail(1, &tx!("cli.edit.nothing_applied"))
        }
    }
}

pub(crate) struct Committed {
    pub document: Value,
    pub message: String,
    pub warnings: Vec<String>,
}

/// Same as `commit`, without exiting the process: the server uses it for each viewer edit.
/// `l` is the language of the message and warnings (the request's, in the server).
pub(crate) fn try_commit(file: &str, before: &Value, ops_list: &[Value], label: &str, by: &str, dry: bool, l: Lang) -> Result<Committed, Vec<Diagnostic>> {
    if ops_list.is_empty() {
        return Err(vec![Diagnostic::error("HIT-P001", "", msg!("cli.edit.no_changes"))]);
    }
    let mut clean = before.clone();
    if let Some(o) = clean.as_object_mut() {
        o.shift_remove("computed");
    }
    // The previous state is computed once, in parallel with the transaction (which brings the new one): both
    // serve for the warnings the change brings and for the project finish message.
    let (res, prev) = std::thread::scope(|sc| {
        let hb = sc.spawn(|| events::scheduled(&clean).ok());
        let r = ops::apply_schedule(before, ops_list);
        (r, hb.join().ok().flatten())
    });
    let (computed, diags, next) = res?;
    let mut after = computed.clone();
    after.as_object_mut().unwrap().shift_remove("computed");
    // Only the warnings this change brings; existing ones are not repeated. With references, the warnings
    // carry the paths given by `schedule_document`.
    let old: Vec<(String, String)> = match &prev {
        Some((_, d)) if !hitos_core::reference::uses_references(before) => d.iter().map(|x| (x.code.to_string(), x.path.clone())).collect(),
        _ => schedule_document(before, Options::default()).map(|(_, d)| d.into_iter().map(|x| (x.code.to_string(), x.path)).collect()).unwrap_or_default(),
    };
    let warnings = diags
        .iter()
        .filter(|d| d.severity == "warning" && !d.code.starts_with("HIT-Q02") && !old.contains(&(d.code.to_string(), d.path.clone())))
        .map(|d| format!("[{}] {}", d.code, tr_in(l, &d.msg)))
        .collect();
    if !dry {
        crate::write_atomic(file, serde_json::to_string_pretty(&computed).unwrap() + "\n")
            .map_err(|e| vec![Diagnostic::error("HIT-S002", "", msg!("cli.err.write", path = file, error = e))])?;
        for w in crate::requests::sync_outgoing(file, &after, by, l) {
            eprintln!("{w}");
        }
        match hitos_runtime::history::History::open(Path::new(file), l) {
            Ok(h) => {
                if let Err(e) = h.record(&clean, &after, ops_list, by, label) {
                    eprintln!("{}", tr_in(l, &msg!("cli.edit.history_not_saved", error = e)));
                }
            }
            Err(e) => eprintln!("{}", tr_in(l, &msg!("cli.edit.history_not_saved", error = e))),
        }
    }
    let finish = match (&prev, &next) {
        (Some((a, _)), Some(b)) => events::finish_event(&after, a, b),
        _ => events::detect(&clean, &after).ok().and_then(|ev| ev.into_iter().find(|e| e["type"] == "hitos.project.finish_changed")),
    };
    let message = match finish {
        Some(e) => tr_in(l, &msg!("cli.edit.finish_changed", label = label, before = e["data"]["before"].as_str().unwrap_or(""),
            after = e["data"]["after"].as_str().unwrap_or(""), delta = signed(e["data"]["deltaDays"].as_f64().unwrap_or(0.0), l))),
        None => tr_in(l, &msg!("cli.edit.finish", label = label, finish = computed["computed"]["finish"].as_str().unwrap_or(""))),
    };
    Ok(Committed { document: computed, message, warnings })
}

/// `+1,5` / `-2`: days with at most one decimal (decimal comma in Spanish and German).
fn signed(x: f64, l: Lang) -> String {
    let r = (x * 10.0).round() / 10.0;
    let s = if r.fract() == 0.0 { format!("{:+}", r as i64) } else { format!("{r:+.1}") };
    if matches!(l, Lang::Es | Lang::De) { s.replace('.', ",") } else { s }
}

fn save(file: &str, doc: &Value) {
    crate::write_atomic(file, serde_json::to_string_pretty(doc).unwrap() + "\n").unwrap_or_else(|e| fail(3, &tx!("cli.err.write", path = file, error = e)));
}

fn calc(doc: &Value) -> Schedule {
    let (plan, d) = parse_plan(&hitos_core::reference::calculable(doc));
    let Some(plan) = plan else {
        print_diags(&d);
        fail(1, &tx!("cli.edit.plan_has_errors"))
    };
    schedule(plan, Options::default()).unwrap_or_else(|d| {
        print_diags(&d);
        fail(1, &tx!("cli.edit.plan_has_errors"))
    })
}

/// Scheduled plan, or exit with its errors.
fn scheduled(doc: &Value) -> Value {
    schedule_document(doc, Options::default()).unwrap_or_else(|d| {
        print_diags(&d);
        fail(1, &tx!("cli.edit.plan_has_errors"))
    }).0
}

fn pos<'a>(args: &'a [String], n: usize) -> Option<&'a str> {
    // Positional arguments: those that are neither options nor option values.
    let mut out = vec![];
    let mut skip = false;
    for a in args {
        if skip {
            skip = false;
            continue;
        }
        if let Some(name) = a.strip_prefix("--") {
            skip = !FLAGS.contains(&name);
            continue;
        }
        if a == "-o" {
            skip = true;
            continue;
        }
        out.push(a.as_str());
    }
    out.get(n).copied()
}

/// Options without a value (internal names, after normalizing aliases).
const FLAGS: [&str; 15] = ["libre", "quitar", "propio", "dry-run", "json", "externo", "cascada", "al-dia", "anual", "force", "costos", "interactivo", "todo", "retry-now", "artifact"];

/// Positional argument `n`; if missing, a usage error naming what is missing (`what` is a `cli.what.*` key).
pub(crate) fn need<'a>(args: &'a [String], n: usize, what: &'static str) -> &'a str {
    pos(args, n).unwrap_or_else(|| fail(2, &tx!("cli.edit.missing", what = Msg::new(what))))
}

fn has(args: &[String], f: &str) -> bool {
    args.iter().any(|a| a == f)
}

fn dur(s: &str) -> String {
    edit::duration_text(s).unwrap_or_else(|e| failm(2, &e))
}

fn num(v: &str) -> f64 {
    v.replace(',', ".").parse::<f64>().unwrap_or_else(|_| fail(2, &tx!("cli.edit.invalid_number", value = v)))
}

fn ensure_item(doc: &Value, id: &str) -> Value {
    doc["items"].as_array().into_iter().flatten().find(|x| x["id"] == id).cloned().unwrap_or_else(|| fail(1, &tx!("cli.edit.no_item", id = id)))
}

/// `ana[50%]; montajes` → new assignments of a task (replaces the existing ones).
fn assignment_ops(doc: &Value, task: &str, text: &str) -> Vec<Value> {
    let mut ops: Vec<Value> = doc["assignments"].as_array().into_iter().flatten().filter(|a| a["task"] == task)
        .map(|a| op("remove", &format!("/assignments/{}/{}", esc(task), esc(a["resource"].as_str().unwrap_or(""))), None)).collect();
    for tok in text.split([';', ',']).map(str::trim).filter(|t| !t.is_empty()) {
        let (rid, units) = match tok.split_once('[') {
            Some((r, u)) => (r.trim(), Some(u.trim_end_matches(']').trim())),
            None => (tok, None),
        };
        let res = doc["resources"].as_array().into_iter().flatten().find(|r| r["id"] == rid || r["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(rid)));
        let Some(res) = res else { fail(1, &tx!("cli.edit.no_resource_create", id = rid)) };
        let id = res["id"].as_str().unwrap_or(rid);
        let mut v = json!({});
        match (res["type"].as_str().unwrap_or("work"), units) {
            ("material", Some(q)) => v["quantity"] = json!(q.parse::<f64>().unwrap_or_else(|_| fail(2, &tx!("cli.edit.invalid_quantity", value = q)))),
            ("cost", Some(q)) => v["amount"] = json!(q.parse::<f64>().unwrap_or_else(|_| fail(2, &tx!("cli.edit.invalid_amount", value = q)))),
            (_, Some(u)) => v["units"] = json!(u),
            _ => {}
        }
        ops.push(op("add", &format!("/assignments/{}/{}", esc(task), esc(id)), Some(v)));
    }
    ops
}

pub(crate) fn new_id() -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let x = t ^ ((std::process::id() as u128) << 64);
    let h = format!("{:032x}", x.wrapping_mul(0x9E37_79B9_7F4A_7C15_F39C_C060_5CED_C835));
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

/// New plan from a template: its tasks, links, calendars, resources and views, with the
/// dates shifted by the same amount as the start and without progress or actuals.
pub(crate) fn from_template(doc: &mut Value, t: &Value, start: &str) {
    let shift = |s: &str| -> String {
        // The template's dates shift by the same amount as the start.
        let (Some(a), Some(b), Some(x)) = (
            hitos_core::calendar::parse_instant(t["project"]["start"].as_str().unwrap_or("")),
            hitos_core::calendar::parse_instant(start),
            hitos_core::calendar::parse_instant(s),
        ) else { return s.to_string() };
        let days = (b.0 - a.0).div_euclid(1440);
        let out = format_instant(x.0 + days * 1440);
        if x.1 { out } else { out[..10].to_string() }
    };
    let mut items = t["items"].as_array().cloned().unwrap_or_default();
    for it in items.iter_mut() {
        let o = it.as_object_mut().unwrap();
        for k in ["actualStart", "actualFinish", "percentComplete", "remainingDuration", "actualCost", "extensions"] {
            o.shift_remove(k);
        }
        if let Some(d) = o.get("deadline").and_then(Value::as_str).map(shift) {
            o.insert("deadline".into(), json!(d));
        }
        if let Some(d) = o.get("constraint").and_then(|c| c["date"].as_str()).map(shift) {
            o.get_mut("constraint").unwrap()["date"] = json!(d);
        }
    }
    doc["items"] = json!(items);
    for k in ["links", "calendars", "resources", "assignments", "views"] {
        if let Some(v) = t.get(k) {
            doc[k] = v.clone();
        }
    }
    if let Some(c) = t["project"]["calendar"].as_str() {
        doc["project"]["calendar"] = json!(c);
    }
}

fn cmd_new(args: &[String]) {
    let file = need(args, 1, "cli.what.plan_file");
    if Path::new(file).exists() {
        fail(1, &tx!("cli.edit.exists", file = file));
    }
    let default_name = tx!("cli.edit.default_project_name");
    let name = opt(args, "--nombre").map_or(default_name.as_str(), |s| s.as_str());
    let start = opt(args, "--inicio").unwrap_or_else(|| fail(2, &tx!("cli.edit.missing_start")));
    let cal = opt(args, "--calendario").map_or("lun-vie-8-17", |s| s.as_str());
    let mut doc = edit::new_project(&new_id(), name, start, cal).unwrap_or_else(|e| failm(2, &e));
    if let Some(c) = opt(args, "--moneda") {
        doc["project"]["currency"] = json!(c);
    }
    if let Some(tpl) = opt(args, "--desde") {
        from_template(&mut doc, &load(tpl), start);
    }
    let (computed, d) = schedule_document(&doc, Options::default()).unwrap_or_else(|d| {
        print_diags(&d);
        fail(1, &tx!("cli.edit.invalid_template"))
    });
    print_diags(&d.into_iter().filter(|x| x.severity == "error").collect::<Vec<_>>());
    save(file, &computed);
    println!("{}", tx!("cli.edit.created", file = file, n = computed["items"].as_array().map_or(0, Vec::len)));
}

fn cmd_show(args: &[String]) {
    let file = need(args, 1, "cli.what.plan_file");
    let doc = scheduled(&load(file));
    let c = &doc["computed"];
    let level_max: usize = opt(args, "--nivel").and_then(|s| s.parse().ok()).unwrap_or(99);
    let costs = has(args, "--costos");
    let items = doc["items"].as_array().cloned().unwrap_or_default();
    let depth = |it: &Value| {
        let mut d = 1;
        let mut p = it["parent"].as_str().map(String::from);
        while let Some(x) = p {
            d += 1;
            p = items.iter().find(|i| i["id"] == x.as_str()).and_then(|i| i["parent"].as_str().map(String::from));
            if d > 64 {
                break;
            }
        }
        d
    };
    let p = &doc["project"];
    println!("{} · {} → {}{}", p["name"].as_str().unwrap_or("Plan"), p["start"].as_str().unwrap_or(""), c["finish"].as_str().unwrap_or(""),
        c["finishVarianceDays"].as_f64().map_or(String::new(), |v| format!(" ({})", tx!("cli.show.vs_baseline_days", delta = crate::decimal(format!("{v:+}"))))));
    if let Some(k) = c["cost"].as_f64() {
        println!("{}", tx!("cli.show.cost", cost = crate::decimal(format!("{k:.2}")), currency = c["currency"].as_str().unwrap_or(""),
            variance = c["costVariance"].as_f64().map_or(String::new(), |v| format!(" ({})", tx!("cli.show.vs_baseline", delta = crate::decimal(format!("{v:+.2}")))))));
    }
    // Earned value (§7.12), with status date and costs in the baseline.
    if let Some(ev) = c["earnedValue"].as_f64() {
        let idx = |k: &str| c[k].as_f64().map_or("—".to_string(), |v| crate::decimal(format!("{v:.2}")));
        let m = |k: &str| crate::decimal(format!("{:.2}", c[k].as_f64().unwrap_or(0.0)));
        println!("{}", tx!("cli.show.ev", pv = m("plannedValue"), ev = crate::decimal(format!("{ev:.2}")), ac = m("actualCost"), spi = idx("spi"), cpi = idx("cpi"), eac = m("eac")));
    }
    let h = |k: &'static str| tr(&Msg::new(k));
    println!("{:<8} {:<44} {:<16} {:<16} {:>7} {:>4} {}", "ID", h("cli.col.name"), h("cli.col.start"), h("cli.col.finish"), h("cli.col.slack"), "%",
        if costs { h("cli.col.cost") } else { String::new() });
    for it in &items {
        let d = depth(it);
        if d > level_max {
            continue;
        }
        let id = it["id"].as_str().unwrap_or("");
        let x = &c["items"][id];
        let mark = match it["type"].as_str() {
            Some("summary") => "▸ ",
            Some("milestone") => "◆ ",
            _ => "",
        };
        let name: String = format!("{}{}{}", "  ".repeat(d - 1), mark, it["name"].as_str().unwrap_or(id)).chars().take(44).collect();
        let slack = x["totalSlackDays"].as_f64().map_or(String::new(), |v| tx!("cli.unit.days_short", n = crate::decimal(format!("{v:.1}"))));
        let crit = if x["critical"] == true { " *" } else { "" };
        let pct = it["percentComplete"].as_i64().map_or(String::new(), |v| format!("{v}"));
        let cost = if costs { x["cost"].as_f64().map_or(String::new(), |v| crate::decimal(format!("{v:.2}"))) } else { String::new() };
        println!("{:<8} {:<44} {:<16} {:<16} {:>7} {:>4} {}{}", id, name, x["start"].as_str().unwrap_or(""), x["finish"].as_str().unwrap_or(""), slack, pct, cost, crit);
    }
    // Other referenced plans (§5.5): read-only, with their dates as last seen.
    for r in c["references"].as_array().into_iter().flatten() {
        let name = r["id"].as_str().unwrap_or("");
        let stale = if r["stale"] == true { tx!("cli.show.ref_stale") } else { String::new() };
        println!("{}", tx!("cli.show.ref_header", name = name, other = r["name"].as_str().unwrap_or(name), read = r["readAt"].as_str().unwrap_or("-"), stale = stale));
        let list = r["items"].as_array().cloned().unwrap_or_default();
        for it in &list {
            let id = it["id"].as_str().unwrap_or("");
            let mut d = 0;
            let mut p = it["parent"].as_str();
            while let Some(q) = p.filter(|_| d < 64) {
                d += 1;
                p = list.iter().find(|i| i["id"] == q).and_then(|i| i["parent"].as_str());
            }
            let mark = match it["type"].as_str() {
                Some("summary") => "▸ ",
                Some("milestone") => "◆ ",
                _ => "",
            };
            let key = it["ref"]["key"].as_str().map_or(String::new(), |k| format!("  #{k}"));
            let broken = if it["ref"]["broken"] == true { tx!("cli.show.ref_broken") } else { String::new() };
            let label: String = format!("{}{}{}{}{}", "  ".repeat(d.max(1) - 1), mark, it["name"].as_str().unwrap_or(id), key, broken).chars().take(44).collect();
            let x = &c["items"][id];
            let pct = it["ref"]["percentComplete"].as_f64().map_or(String::new(), |v| format!("{v}"));
            println!("{:<8} {:<44} {:<16} {:<16} {:>7} {:>4}", id, label, x["start"].as_str().unwrap_or(""), x["finish"].as_str().unwrap_or(""), "", pct);
        }
    }
    println!("{}", tx!("cli.show.legend"));
}

/// Item type written in any of the three languages.
fn item_kind(s: &str) -> Option<&'static str> {
    match s.to_lowercase().as_str() {
        "tarea" | "task" | "vorgang" | "aufgabe" => Some("task"),
        "hito" | "milestone" | "meilenstein" => Some("milestone"),
        "resumen" | "summary" | "fase" | "phase" | "sammelvorgang" => Some("summary"),
        _ => None,
    }
}

fn cmd_add(args: &[String]) {
    let file = need(args, 1, "cli.what.plan_file");
    let kind = need(args, 2, "cli.what.item_type");
    let kind = item_kind(kind).unwrap_or_else(|| fail(2, &tx!("cli.edit.unknown_type", kind = kind)));
    let name = need(args, 3, "cli.what.name");
    let doc = load(file);
    let id = opt(args, "--id").cloned().unwrap_or_else(|| edit::next_id(&doc, if kind == "summary" { "F" } else if kind == "milestone" { "M" } else { "T" }));
    let mut it = json!({"id": id, "type": kind, "name": name});
    if kind == "task" {
        it["duration"] = json!(dur(opt(args, "--duracion").map_or("1d", |s| s.as_str())));
    }
    if let Some(p) = opt(args, "--bajo") {
        ensure_item(&doc, p);
        it["parent"] = json!(p);
    }
    if let Some(v) = opt(args, "--costo-fijo") {
        it["fixedCost"] = json!(num(v));
    }
    if let Some(v) = opt(args, "--fecha-limite") {
        it["deadline"] = json!(v);
    }
    if let Some(v) = opt(args, "--clase") {
        it["class"] = json!(v);
    }
    let mut add = op("add", "/items/-", Some(it));
    if let Some(a) = opt(args, "--despues") {
        let after = ensure_item(&doc, a);
        add["after"] = json!(a);
        if opt(args, "--bajo").is_none() {
            add["parent"] = after.get("parent").cloned().unwrap_or(Value::Null);
        }
    }
    let mut ops = vec![add];
    // Predecessors and resources are read on the plan with the item already added.
    let staged = ops::apply(&doc, &ops).unwrap_or_else(|d| {
        print_diags(&d);
        fail(1, &tx!("cli.edit.not_added"))
    });
    if let Some(p) = opt(args, "--pred") {
        ops.extend(edit::set_predecessors(&staged, &id, p).unwrap_or_else(|e| failm(2, &e)));
    }
    if let Some(s) = opt(args, "--succ") {
        ops.extend(edit::set_successors(&staged, &id, s).unwrap_or_else(|e| failm(2, &e)));
    }
    if let Some(r) = opt(args, "--recursos") {
        ops.extend(assignment_ops(&staged, &id, r));
    }
    commit(file, &doc, ops, &tx!("cli.label.added", id = id, name = name), args);
}

fn cmd_set(args: &[String]) {
    let file = need(args, 1, "cli.what.plan_file");
    let id = need(args, 2, "cli.what.id");
    let doc = load(file);
    let it = ensure_item(&doc, id);
    let p = |f: &str| format!("/items/{}/{f}", esc(id));
    let mut ops = vec![];
    let mut set = |f: &str, v: Option<Value>| match v {
        Some(v) => ops.push(op("replace", &p(f), Some(v))),
        None if it.get(f).is_some() => ops.push(op("remove", &p(f), None)),
        None => {}
    };
    if let Some(v) = opt(args, "--nombre") {
        set("name", Some(json!(v)));
    }
    if let Some(v) = opt(args, "--duracion") {
        let d = if v.trim().starts_with(['+', '-']) { edit::duration_change(&calc(&doc), id, v).unwrap_or_else(|e| failm(2, &e)) } else { dur(v) };
        set("duration", Some(json!(d)));
    }
    if let Some(v) = opt(args, "--nota") {
        set("notes", Some(json!(v)));
    }
    if let Some(v) = opt(args, "--costo-fijo") {
        set("fixedCost", Some(json!(num(v))));
    }
    for (flag, field) in [("--fecha-limite", "deadline"), ("--calendario", "calendar"), ("--clase", "class")] {
        if let Some(v) = opt(args, flag) {
            set(field, if v == "-" { None } else { Some(json!(v)) });
        }
    }
    if let Some(v) = opt(args, "--restriccion") {
        ops.extend(edit::set_constraint(&doc, id, v, lang()).unwrap_or_else(|e| failm(2, &e)));
    }
    // Dates written as in MS Project: the start sets SNET (or the actual start), the finish changes the duration
    // (or the remaining one, or the actual finish) and --restante accepts +2d.
    let mut notes = vec![];
    for flag in ["--inicio", "--fin", "--restante"] {
        if let Some(v) = opt(args, flag) {
            let (o, note) = match flag {
                "--inicio" => edit::set_start(&doc, id, v, lang()),
                "--fin" => edit::set_finish(&doc, &calc(&doc), id, v, lang()),
                _ => edit::remaining(&doc, &calc(&doc), id, v),
            }
            .unwrap_or_else(|e| failm(2, &e));
            ops.extend(o);
            notes.extend(note);
        }
    }
    for n in notes {
        eprintln!("{} {}", tx!("cli.edit.note_prefix"), tr(&n));
    }
    if let Some(v) = opt(args, "--pred") {
        ops.extend(edit::set_predecessors(&doc, id, v).unwrap_or_else(|e| failm(2, &e)));
    }
    if let Some(v) = opt(args, "--succ") {
        ops.extend(edit::set_successors(&doc, id, v).unwrap_or_else(|e| failm(2, &e)));
    }
    if let Some(v) = opt(args, "--recursos") {
        ops.extend(assignment_ops(&doc, id, v));
    }
    commit(file, &doc, ops, &tx!("cli.label.changed", id = id), args);
}

fn cmd_simple(cmd: &str, args: &[String]) {
    let file = need(args, 1, "cli.what.plan_file");
    let doc = load(file);
    let (ops, label) = match cmd {
        "remove" => {
            let id = need(args, 2, "cli.what.id");
            ensure_item(&doc, id);
            let mut o = op("remove", &format!("/items/{}", esc(id)), None);
            if has(args, "--cascada") {
                o["cascade"] = json!(true);
            }
            (vec![o], tx!("cli.label.removed", id = id))
        }
        "indent" => {
            let id = need(args, 2, "cli.what.id");
            (edit::indent(&doc, id).unwrap_or_else(|e| failm(1, &e)), tx!("cli.label.indented", id = id))
        }
        "outdent" => {
            let id = need(args, 2, "cli.what.id");
            (edit::outdent(&doc, id).unwrap_or_else(|e| failm(1, &e)), tx!("cli.label.outdented", id = id))
        }
        "move" => {
            let id = need(args, 2, "cli.what.id");
            let mut o = op("move", &format!("/items/{}", esc(id)), None);
            match (opt(args, "--despues"), opt(args, "--antes"), opt(args, "--bajo")) {
                (Some(a), _, b) => {
                    o["after"] = json!(a);
                    o["parent"] = b.map(|x| json!(x)).unwrap_or_else(|| ensure_item(&doc, a).get("parent").cloned().unwrap_or(Value::Null));
                }
                (None, Some(a), b) => {
                    o["before"] = json!(a);
                    o["parent"] = b.map(|x| json!(x)).unwrap_or_else(|| ensure_item(&doc, a).get("parent").cloned().unwrap_or(Value::Null));
                }
                (None, None, Some(b)) => o["parent"] = json!(b),
                _ => fail(2, &tx!("cli.edit.move_where")),
            }
            (vec![o], tx!("cli.label.moved", id = id))
        }
        "link" => {
            let (a, b) = (need(args, 2, "cli.what.predecessor"), need(args, 3, "cli.what.successor"));
            // New or existing: only what is given changes (type, lag, strength).
            let mut ops = edit::set_link(&doc, a, b, opt(args, "--tipo").map(String::as_str), opt(args, "--desfase").map(String::as_str)).unwrap_or_else(|e| failm(2, &e));
            if let Some(f) = opt(args, "--fuerza") {
                match ops.iter_mut().find(|o| o["op"] == "add") {
                    Some(o) => o["value"]["strength"] = json!(f),
                    None => ops.push(op("replace", &format!("/links/{}/{}/strength", esc(a), esc(b)), Some(json!(f)))),
                }
            }
            (ops, tx!("cli.label.linked", from = a, to = b))
        }
        "unlink" => {
            let (a, b) = (need(args, 2, "cli.what.predecessor"), need(args, 3, "cli.what.successor"));
            (vec![op("remove", &format!("/links/{}/{}", esc(a), esc(b)), None)], tx!("cli.label.unlinked", from = a, to = b))
        }
        "assign" => {
            let (t, r) = (need(args, 2, "cli.what.task"), need(args, 3, "cli.what.resource"));
            let mut v = json!({});
            if let Some(u) = opt(args, "--unidades") {
                v["units"] = json!(u);
            }
            for (f, k) in [("--cantidad", "quantity"), ("--importe", "amount")] {
                if let Some(x) = opt(args, f) {
                    v[k] = json!(num(x));
                }
            }
            (vec![op("add", &format!("/assignments/{}/{}", esc(t), esc(r)), Some(v))], tx!("cli.label.assigned", resource = r, task = t))
        }
        "unassign" => {
            let (t, r) = (need(args, 2, "cli.what.task"), need(args, 3, "cli.what.resource"));
            (vec![op("remove", &format!("/assignments/{}/{}", esc(t), esc(r)), None)], tx!("cli.label.unassigned", resource = r, task = t))
        }
        _ => unreachable!(),
    };
    commit(file, &doc, ops, &label, args);
}

fn cmd_progress(args: &[String]) {
    let file = need(args, 1, "cli.what.plan_file");
    let doc = load(file);
    let s = calc(&doc);
    // `--remaining` arrives as `--restante`; this command's Spanish name is `--falta`.
    let remaining = opt(args, "--falta").or(opt(args, "--restante"));
    let ops = match (pos(args, 2), opt(args, "--estado")) {
        (None, Some(st)) if has(args, "--al-dia") => edit::update_through(&doc, &s, st).unwrap_or_else(|e| failm(2, &e)),
        (None, Some(st)) => vec![op("replace", "/project/statusDate", Some(json!(st)))],
        (Some(id), st) => {
            let pct = opt(args, "--pct").map(|p| p.trim_end_matches('%').parse().unwrap_or_else(|_| fail(2, &tx!("cli.edit.invalid_percent"))));
            let mut ops = edit::progress(&doc, &s, id, pct, remaining.map(String::as_str), opt(args, "--inicio").map(String::as_str),
                opt(args, "--fin").map(String::as_str), lang()).unwrap_or_else(|e| failm(1, &e));
            if let Some(st) = st {
                ops.insert(0, op("replace", "/project/statusDate", Some(json!(st))));
            }
            ops
        }
        (None, None) => fail(2, &tx!("cli.edit.progress_what")),
    };
    commit(file, &doc, ops, &tx!("cli.label.progress"), args);
}

fn find_res<'a>(doc: &'a Value, id: &str) -> &'a Value {
    doc["resources"].as_array().into_iter().flatten().find(|r| r["id"] == id).unwrap_or_else(|| fail(1, &tx!("cli.edit.no_resource", id = id)))
}

/// Capacity for display: `1` → `100%`, `"50%"` as is.
fn units_label(v: &Value) -> String {
    match v {
        Value::Null => "100%".into(),
        Value::String(s) => s.clone(),
        v => v.as_f64().map_or(v.to_string(), |n| format!("{}%", (n * 100.0).round())),
    }
}

/// Resource type for display.
pub(crate) fn resource_type_text(t: &str) -> String {
    match t {
        "work" => tx!("cli.rtype.work"),
        "material" => tx!("cli.rtype.material"),
        "cost" => tx!("cli.rtype.cost"),
        o => o.to_string(),
    }
}

/// Resource origin for display: own or external.
pub(crate) fn resource_kind_text(kind: &Value) -> String {
    if kind == "external" { tx!("cli.rkind.external") } else { tx!("cli.rkind.internal") }
}

fn cmd_resource(args: &[String]) {
    let sub = need(args, 1, "cli.what.resource_sub");
    let file = need(args, 2, "cli.what.plan_file");
    let doc = load(file);
    match sub {
        "list" => {
            let d = scheduled(&doc);
            let h = |k: &'static str| tr(&Msg::new(k));
            println!("{:<14} {:<24} {:<9} {:<8} {:<16} {:>10} {:>9} {:>11} {:>6} {}", "ID", h("cli.col.name"), h("cli.col.type"), h("cli.col.origin"),
                h("cli.col.calendar"), h("cli.col.capacity"), h("cli.col.hours"), h("cli.col.cost"), h("cli.col.peak"), h("cli.col.overallocated"));
            for r in doc["resources"].as_array().into_iter().flatten() {
                let id = r["id"].as_str().unwrap_or("");
                let c = &d["computed"]["resources"][id];
                let cost: f64 = d["computed"]["items"].as_object().into_iter().flatten()
                    .flat_map(|(k, v)| if doc["items"].as_array().into_iter().flatten().any(|i| i["id"] == k.as_str() && i["type"] != "summary") { v["assignments"].as_array().cloned().unwrap_or_default() } else { vec![] })
                    .filter(|a| a["resource"] == id).filter_map(|a| a["cost"].as_f64()).sum::<f64>() + 0.0;
                let cal = r["calendar"].as_str().map_or_else(|| format!("({})", doc["project"]["calendar"].as_str().unwrap_or("standard")), String::from);
                let n = r["availability"].as_array().map_or(0, Vec::len);
                let cap = format!("{}{}", units_label(&r["maxUnits"]), if n > 0 { format!(" +{n}p") } else { String::new() });
                println!("{:<14} {:<24} {:<9} {:<8} {:<16} {:>10} {:>9} {:>11} {:>5}% {}", id, r["name"].as_str().unwrap_or(""), resource_type_text(r["type"].as_str().unwrap_or("work")),
                    resource_kind_text(&r["kind"]), cal, cap, c["workHours"].as_f64().map_or(String::new(), |h| crate::decimal(format!("{h:.1}"))), crate::decimal(format!("{cost:.2}")),
                    c["peakPercent"].as_i64().unwrap_or(0), c["firstOverallocation"].as_str().map_or(String::new(), |f| tx!("cli.res.overallocated_since", n = c["overallocatedDays"].clone(), date = f)));
            }
            if doc["resources"].as_array().into_iter().flatten().any(|r| r.get("availability").is_some()) {
                println!("{}", tx!("cli.res.availability_legend"));
            }
        }
        "add" => {
            let id = need(args, 3, "cli.what.resource_id");
            let mut r = json!({"id": id, "name": opt(args, "--nombre").map_or(id, |s| s.as_str())});
            if let Some(t) = opt(args, "--tipo") {
                r["type"] = json!(t);
            }
            if has(args, "--externo") {
                r["kind"] = json!("external");
            }
            for (f, k) in [("--empresa", "company"), ("--grupo", "group"), ("--email", "email"), ("--calendario", "calendar"), ("--unidad", "unit")] {
                if let Some(v) = opt(args, f) {
                    r[k] = json!(v);
                }
            }
            if let Some(c) = opt(args, "--capacidad") {
                r["maxUnits"] = edit::units_value(c).unwrap_or_else(|e| failm(2, &e));
            }
            let mut rate = json!({});
            for (f, k) in [("--tarifa", "hour"), ("--por-uso", "perUse"), ("--por-unidad", "perUnit")] {
                if let Some(v) = opt(args, f) {
                    rate[k] = json!(num(v));
                }
            }
            if rate.as_object().is_some_and(|o| !o.is_empty()) {
                r["rates"] = json!([rate]);
            }
            commit(file, &doc, vec![op("add", "/resources/-", Some(r))], &tx!("cli.label.resource_added", id = id), args);
        }
        "set" => {
            let id = need(args, 3, "cli.what.resource_id");
            let r = find_res(&doc, id).clone();
            let p = |f: &str| format!("/resources/{}/{f}", esc(id));
            let mut ops = vec![];
            // "-" removes the field.
            let mut set = |f: &str, v: Option<Value>| match v {
                Some(v) => ops.push(op("replace", &p(f), Some(v))),
                None if r.get(f).is_some() => ops.push(op("remove", &p(f), None)),
                None => {}
            };
            for (flag, field) in [("--nombre", "name"), ("--empresa", "company"), ("--grupo", "group"), ("--email", "email"), ("--calendario", "calendar"), ("--unidad", "unit"), ("--tipo", "type")] {
                if let Some(v) = opt(args, flag) {
                    if field == "calendar" && v != "-" && !doc["calendars"].as_array().into_iter().flatten().any(|c| c["id"] == v.as_str()) {
                        fail(1, &tx!("cli.edit.no_calendar_create", id = v, file = file));
                    }
                    set(field, if v == "-" { None } else { Some(json!(v)) });
                }
            }
            if let Some(v) = opt(args, "--capacidad") {
                set("maxUnits", if v == "-" { None } else { Some(edit::units_value(v).unwrap_or_else(|e| failm(2, &e))) });
            }
            if has(args, "--externo") {
                set("kind", Some(json!("external")));
            }
            if has(args, "--propio") {
                set("kind", None);
            }
            let mut rates = r["rates"].as_array().cloned().unwrap_or_default();
            let mut touched = false;
            for (f, k) in [("--tarifa", "hour"), ("--por-uso", "perUse"), ("--por-unidad", "perUnit")] {
                if let Some(v) = opt(args, f) {
                    if rates.is_empty() {
                        rates.push(json!({}));
                    }
                    // The current rate is the first one without a start date; if all have one, the first.
                    let i = rates.iter().position(|x| x.get("from").is_none()).unwrap_or(0);
                    rates[i][k] = json!(num(v));
                    touched = true;
                }
            }
            if touched {
                set("rates", Some(json!(rates)));
            }
            commit(file, &doc, ops, &tx!("cli.label.resource_changed", id = id), args);
        }
        "ausencia" => {
            let id = need(args, 3, "cli.what.resource_id");
            let from = opt(args, "--desde").or(opt(args, "--fecha")).unwrap_or_else(|| fail(2, &tx!("cli.edit.missing_from")));
            let to = opt(args, "--hasta").map(String::as_str);
            let sh = opt(args, "--horario").map_or(vec![], |h| edit::shifts_text(h).unwrap_or_else(|e| failm(2, &e)));
            let ops = edit::absence(&doc, id, from, to, &sh, opt(args, "--nombre").map(String::as_str), lang()).unwrap_or_else(|e| failm(1, &e));
            let cal = ops.iter().find_map(|o| o["value"]["id"].as_str().map(String::from));
            let label = tx!("cli.label.absence", id = id, from = from, to = to.map_or(String::new(), |t| format!(" → {t}")),
                calendar = cal.map_or(String::new(), |c| format!(" ({})", tx!("cli.label.own_calendar_created", id = c))));
            commit(file, &doc, ops, &label, args);
        }
        "disponible" => {
            let id = need(args, 3, "cli.what.resource_id");
            let ops = if has(args, "--quitar") {
                edit::set_availability(&doc, id, &[]).unwrap_or_else(|e| failm(1, &e))
            } else {
                let units = opt(args, "--capacidad").unwrap_or_else(|| fail(2, &tx!("cli.edit.missing_capacity")));
                edit::add_availability(&doc, id, opt(args, "--desde").map(String::as_str), opt(args, "--hasta").map(String::as_str), units).unwrap_or_else(|e| failm(2, &e))
            };
            if ops.is_empty() {
                fail(1, &tx!("cli.edit.no_availability", id = id));
            }
            commit(file, &doc, ops, &tx!("cli.label.availability_changed", id = id), args);
        }
        "remove" => {
            let id = need(args, 3, "cli.what.resource_id");
            let mut ops: Vec<Value> = doc["assignments"].as_array().into_iter().flatten().filter(|a| a["resource"] == id)
                .map(|a| op("remove", &format!("/assignments/{}/{}", esc(a["task"].as_str().unwrap_or("")), esc(id)), None)).collect();
            ops.push(op("remove", &format!("/resources/{}", esc(id)), None));
            commit(file, &doc, ops, &tx!("cli.label.resource_removed", id = id), args);
        }
        o => fail(2, &tx!("cli.edit.unknown_subcommand", name = o)),
    }
}

fn shifts_label(v: &Value) -> String {
    match v.as_array() {
        Some(a) if !a.is_empty() => a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "),
        _ => tx!("cli.cal.nonworking"),
    }
}

fn shifts_minutes(v: &Value) -> i64 {
    v.as_array().into_iter().flatten().filter_map(Value::as_str).filter_map(|s| {
        let (a, b) = s.split_once('-')?;
        let m = |x: &str| x.split_once(':').and_then(|(h, m)| Some(h.parse::<i64>().ok()? * 60 + m.parse::<i64>().ok()?));
        Some(m(b)? - m(a)?)
    }).sum()
}

fn hours(m: f64) -> String {
    let h = (m * 100.0).round() / 100.0;
    if h.fract() == 0.0 { format!("{}", h as i64) } else { crate::decimal(format!("{h}")) }
}

fn exception_label(e: &Value) -> String {
    let s = |k: &str| e[k].as_str().unwrap_or("");
    let when = if e["every"] == "year" {
        tx!("cli.cal.every_year", date = s("date"))
    } else if !s("from").is_empty() {
        format!("{} → {}", s("from"), s("to"))
    } else {
        s("date").to_string()
    };
    format!("{when:<26} {:<24} {}", shifts_label(&e["shifts"]), s("name"))
}

fn users_text(users: &[Msg]) -> String {
    users.iter().map(tr).collect::<Vec<_>>().join(", ")
}

fn cmd_calendar_show(doc: &Value, cal: &str) {
    let d = scheduled(doc);
    let raw = doc["calendars"].as_array().into_iter().flatten().find(|c| c["id"] == cal).cloned().unwrap_or_else(|| fail(1, &tx!("cli.edit.no_calendar", id = cal)));
    let c = &d["computed"]["calendars"][cal];
    let mut head = tx!("cli.cal.title", id = cal);
    if let Some(n) = raw["name"].as_str().filter(|n| *n != cal) {
        head += &format!(" «{n}»");
    }
    if let Some(b) = raw["base"].as_str() {
        head += &format!(" · {}", tx!("cli.cal.inherits", base = b));
    }
    println!("{head}");
    let users = edit::calendar_users(doc, cal);
    println!("{}", tx!("cli.cal.used_by", users = if users.is_empty() { tx!("cli.cal.nobody") } else { users_text(&users) }));
    if c.is_null() {
        // Engine without `computed.calendars`: shows what is written, without inheritance.
        println!("{}", tx!("cli.cal.raw_note"));
        println!("{}", tx!("cli.cal.raw", workdays = raw["workdays"].clone(), shifts = raw["shifts"].clone(), week = raw["week"].clone()));
        for e in raw["exceptions"].as_array().into_iter().flatten() {
            println!("  {}", exception_label(e));
        }
        return;
    }
    for i in 1..=7i64 {
        let w = &c["week"][i.to_string()];
        let m = shifts_minutes(w);
        println!("  {:<4} {:<36} {}", weekday_short(lang(), i), shifts_label(w), if m > 0 { tx!("cli.unit.hours", n = hours(m as f64 / 60.0)) } else { String::new() });
    }
    println!("{}", tx!("cli.cal.hours", day = c["hoursPerDay"].as_f64().map_or("?".into(), hours), week = c["hoursPerWeek"].as_f64().map_or("?".into(), hours)));
    let ex = c["exceptions"].as_array().cloned().unwrap_or_default();
    println!("{}", tx!("cli.cal.exceptions", n = if ex.is_empty() { tx!("cli.cal.none") } else { ex.len().to_string() }));
    for e in &ex {
        let origin = e["source"].as_str().filter(|o| *o != cal).map_or(String::new(), |o| format!("  ({})", tx!("cli.cal.from_calendar", id = o)));
        println!("  {}{origin}", exception_label(e));
    }
}

fn cmd_calendar(args: &[String]) {
    let sub = need(args, 1, "cli.what.calendar_sub");
    let file = need(args, 2, "cli.what.plan_file");
    let doc = load(file);
    let cals = doc["calendars"].as_array().cloned().unwrap_or_default();
    let get = |id: &str| cals.iter().find(|c| c["id"] == id).cloned().unwrap_or_else(|| fail(1, &tx!("cli.edit.no_calendar", id = id)));
    match sub {
        "list" => {
            for c in &cals {
                let id = c["id"].as_str().unwrap_or("");
                let mut parts = vec![];
                if let Some(b) = c["base"].as_str() {
                    parts.push(tx!("cli.cal.inherits", base = b));
                }
                if let Some(w) = c["workdays"].as_array() {
                    parts.push(tx!("cli.cal.days", days = Value::Array(w.clone())));
                }
                if c.get("shifts").is_some() {
                    parts.push(shifts_label(&c["shifts"]));
                }
                parts.push(tx!("cli.cal.n_exceptions", n = c["exceptions"].as_array().map_or(0, Vec::len) + c["holidays"].as_array().map_or(0, Vec::len)));
                println!("{:<16} {}{}", id, parts.join(" · "), if doc["project"]["calendar"] == id { format!(" ({})", tx!("cli.cal.project_calendar")) } else { String::new() });
            }
            println!("{}", tx!("cli.cal.list_footer", file = file, presets = edit::PRESETS.join(", ")));
        }
        "show" => cmd_calendar_show(&doc, need(args, 3, "cli.what.calendar")),
        "add" => {
            let name = need(args, 3, "cli.what.calendar_preset");
            let c = edit::calendar_preset(name).unwrap_or_else(|| fail(2, &tx!("cli.cal.presets", presets = edit::PRESETS.join(", "))));
            commit(file, &doc, vec![op("add", "/calendars/-", Some(c))], &tx!("cli.label.calendar_added", id = name), args);
        }
        "new" => {
            let id = pos(args, 3);
            let name = opt(args, "--nombre").map(String::as_str).or(id).unwrap_or_else(|| fail(2, &tx!("cli.cal.missing_id")));
            let (id, ops) = edit::new_calendar(&doc, id, name, opt(args, "--base").map(String::as_str), opt(args, "--preset").map(String::as_str))
                .unwrap_or_else(|e| failm(2, &e));
            let base = ops[0]["value"]["base"].as_str().map_or(String::new(), |b| format!(", {}", tx!("cli.cal.inherits", base = b)));
            commit(file, &doc, ops, &tx!("cli.label.calendar_created", id = id, base = base), args);
        }
        "set" => {
            let cal = need(args, 3, "cli.what.calendar");
            let c = get(cal);
            let p = |f: &str| format!("/calendars/{}/{f}", esc(cal));
            let mut ops = vec![];
            let set = |ops: &mut Vec<Value>, f: &str, v: Option<Value>| match v {
                Some(v) => ops.push(op("replace", &p(f), Some(v))),
                None if c.get(f).is_some() => ops.push(op("remove", &p(f), None)),
                None => {}
            };
            if let Some(v) = opt(args, "--nombre") {
                set(&mut ops, "name", Some(json!(v)));
            }
            if let Some(v) = opt(args, "--dias") {
                set(&mut ops, "workdays", if v == "-" { None } else { Some(json!(edit::weekdays_text(v, lang()).unwrap_or_else(|e| failm(2, &e)))) });
            }
            if let Some(v) = opt(args, "--horas-dia") {
                let h = (v != "-").then(|| v.replace(',', ".").parse::<f64>().ok().filter(|h| *h > 0.0 && *h <= 24.0).unwrap_or_else(|| fail(2, &tx!("cli.cal.invalid_hours", value = v))));
                set(&mut ops, "hoursPerDay", h.map(|h| if h.fract() == 0.0 { json!(h as i64) } else { json!(h) }));
            }
            if let Some(v) = opt(args, "--base") {
                if v != "-" {
                    if v == cal {
                        fail(2, &tx!("cli.cal.self_base"));
                    }
                    get(v);
                }
                set(&mut ops, "base", (v != "-").then(|| json!(v)));
            }
            // --horario without --dia: general schedule. --dia X followed by --horario or --libre: that day.
            let mut day: Option<Vec<i64>> = None;
            let mut i = 0;
            while i < args.len() {
                let val = || args.get(i + 1).map(String::as_str).unwrap_or_else(|| fail(2, &tx!("cli.edit.missing_value", flag = args[i].clone())));
                match args[i].as_str() {
                    "--dia" => {
                        if day.is_some() {
                            fail(2, &tx!("cli.cal.day_needs_hours"));
                        }
                        day = Some(edit::weekdays_text(val(), lang()).unwrap_or_else(|e| failm(2, &e)));
                        i += 1;
                    }
                    "--horario" => {
                        let v = val();
                        let sh = (v != "-").then(|| edit::shifts_text(v).unwrap_or_else(|e| failm(2, &e)));
                        match day.take() {
                            Some(ds) => {
                                for d in ds {
                                    ops.extend(edit::calendar_week(&doc, cal, d, sh.clone()).unwrap_or_else(|e| failm(2, &e)));
                                }
                            }
                            None => set(&mut ops, "shifts", sh.map(|s| json!(s))),
                        }
                        i += 1;
                    }
                    "--libre" => {
                        let ds = day.take().unwrap_or_else(|| fail(2, &tx!("cli.cal.nonworking_needs_day")));
                        for d in ds {
                            ops.extend(edit::calendar_week(&doc, cal, d, Some(vec![])).unwrap_or_else(|e| failm(2, &e)));
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            if day.is_some() {
                fail(2, &tx!("cli.cal.day_needs_hours_long"));
            }
            commit(file, &doc, ops, &tx!("cli.label.calendar_changed", id = cal), args);
        }
        "default" => {
            let cal = need(args, 3, "cli.what.calendar");
            get(cal);
            commit(file, &doc, vec![op("replace", "/project/calendar", Some(json!(cal)))], &tx!("cli.label.calendar_default", id = cal), args);
        }
        "remove" => {
            let cal = need(args, 3, "cli.what.calendar");
            get(cal);
            let users = edit::calendar_users(&doc, cal);
            if !users.is_empty() {
                fail(1, &tx!("cli.cal.in_use", id = cal, users = users_text(&users)));
            }
            commit(file, &doc, vec![op("remove", &format!("/calendars/{}", esc(cal)), None)], &tx!("cli.label.calendar_removed", id = cal), args);
        }
        "exception" => {
            let cal = need(args, 3, "cli.what.calendar");
            let date = opt(args, "--fecha").or(opt(args, "--desde")).unwrap_or_else(|| fail(2, &tx!("cli.cal.missing_date")));
            let sh = opt(args, "--horario").map_or(vec![], |h| edit::shifts_text(h).unwrap_or_else(|e| failm(2, &e)));
            let e = edit::exception_value(date, opt(args, "--hasta").map(String::as_str), has(args, "--anual"), &sh, opt(args, "--nombre").map(String::as_str))
                .unwrap_or_else(|e| failm(2, &e));
            commit(file, &doc, edit::add_exception(&doc, cal, e).unwrap_or_else(|e| failm(1, &e)), &tx!("cli.label.exception_added", id = cal), args);
        }
        "remove-exception" => {
            let cal = need(args, 3, "cli.what.calendar");
            let date = opt(args, "--fecha").or(opt(args, "--desde"));
            let ops = edit::remove_exception(&doc, cal, date.map(String::as_str), opt(args, "--nombre").map(String::as_str)).unwrap_or_else(|e| failm(1, &e));
            commit(file, &doc, ops, &tx!("cli.label.exception_removed", id = cal), args);
        }
        "import-ics" => {
            let cal = need(args, 3, "cli.what.calendar");
            let path = need(args, 4, "cli.what.ics_file");
            let text = std::fs::read_to_string(path).unwrap_or_else(|e| fail(3, &tx!("cli.err.read", path = path, error = e)));
            let ops = edit::import_ics(&doc, cal, &text).unwrap_or_else(|e| failm(1, &e));
            commit(file, &doc, ops, &tx!("cli.label.ics_imported", n = edit::ics_days(&text).len(), id = cal), args);
        }
        o => fail(2, &tx!("cli.edit.unknown_subcommand", name = o)),
    }
}

/// `hitos level plan.hitos [--clear]`: level resources (§7.13) or clear the leveling.
fn cmd_level(args: &[String]) {
    let file = need(args, 1, "cli.what.plan_file");
    let doc = load(file);
    if has(args, "--quitar") {
        let ops = hitos_core::leveling::clear(&doc);
        if ops.is_empty() {
            println!("{}", tx!("cli.level.nothing"));
            return;
        }
        commit(file, &doc, ops, &tx!("cli.label.level_cleared"), args);
        return;
    }
    let r = hitos_core::leveling::level(&doc).unwrap_or_else(|e| failm(1, &e));
    if r.ops.is_empty() {
        println!("{}", tx!("cli.level.unchanged"));
    } else {
        commit(file, &doc, r.ops, &tx!("cli.label.leveled"), args);
    }
    println!("{}", tx!("cli.level.delayed", n = r.delayed.len(), list = r.delayed.join(", ")));
    if let Some((res, day)) = r.unresolved.first() {
        println!("{}", tx!("cli.level.unresolved", n = r.unresolved.len(), resource = res, day = day));
    }
}

fn cmd_baseline(args: &[String]) {
    let file = need(args, 1, "cli.what.plan_file");
    let doc = load(file);
    if let Some(b) = opt(args, "--activa") {
        let ops = edit::baseline_active(&doc, b).unwrap_or_else(|e| failm(1, &e));
        commit(file, &doc, ops, &tx!("cli.label.baseline_active", id = b), args);
        return;
    }
    if let Some(a) = opt(args, "--comparar") {
        let b = pos(args, 2).unwrap_or_else(|| fail(2, &tx!("cli.bl.compare_usage")));
        let diff = hitos_core::baseline::compare(&doc, a, b).unwrap_or_else(|e| failm(1, &e));
        println!("{}", tx!("cli.bl.compare_count", n = diff.len(), a = a, b = b));
        for (id, x, y) in diff {
            println!("  {id}: {x} → {y}");
        }
        return;
    }
    let id = opt(args, "--id").map_or("BL0", |s| s.as_str());
    let only: Option<Vec<String>> = opt(args, "--solo").map(|s| s.split(',').map(|x| x.trim().to_string()).collect());
    let target = opt(args, "-o").map_or(file, |s| s.as_str());
    if target == file {
        let ops = edit::baseline_save(&doc, id, opt(args, "--nombre").map(|s| s.as_str()), only.as_deref()).unwrap_or_else(|e| failm(1, &e));
        commit(file, &doc, ops, &tx!("cli.label.baseline_saved", id = id), args);
    } else {
        let out = hitos_core::baseline::capture(&doc, id, opt(args, "--nombre").map(|s| s.as_str()), only.as_deref()).unwrap_or_else(|e| {
            print_diags(&e);
            fail(1, &tx!("cli.bl.not_saved"))
        });
        save(target, &scheduled(&out));
        println!("{}", tx!("cli.bl.saved_in", id = id, path = target));
    }
}

fn cmd_trigger(args: &[String]) -> bool {
    match pos(args, 1) {
        Some("recipes" | "recetas") => {
            for (id, desc, en) in edit::RECIPES {
                let name = if lang() == Lang::Es { id } else { en };
                println!("{name:<24} {}", tr(&Msg::new(desc)));
            }
            println!("{}", tx!("cli.trigger.actions_help"));
            true
        }
        Some("add") => {
            let file = need(args, 2, "cli.what.plan_file");
            let doc = load(file);
            let mut actions = vec![];
            for (flag, action) in [("--avisar", "email.send"), ("--api", "webhook.call"), ("--agente", "agent.run"), ("--programa", "command.run"), ("--publicar", "event.publish")] {
                for (i, a) in args.iter().enumerate() {
                    if a == flag {
                        actions.push((action, args.get(i + 1).map(String::as_str).unwrap_or_else(|| fail(2, &tx!("cli.trigger.missing_alias", flag = flag)))));
                    }
                }
            }
            let recipe = opt(args, "--receta").map_or("", |s| s.as_str());
            let r = Recipe {
                name: edit::recipe_id(recipe).unwrap_or(recipe),
                task: opt(args, "--tarea").map(String::as_str),
                class: opt(args, "--clase").map(String::as_str),
                days: opt(args, "--dias").map(|d| d.replace(',', ".").parse().unwrap_or_else(|_| fail(2, &tx!("cli.trigger.invalid_days")))),
                // `--to` arrives as `--hasta`.
                to: opt(args, "--para").or(opt(args, "--hasta")).map(String::as_str),
                actions,
            };
            // Review recipes give one trigger per event; `--id` names the first.
            let mut ts = edit::recipe_all(&doc, &r, lang()).unwrap_or_else(|e| failm(2, &e));
            if let (Some(id), Some(t)) = (opt(args, "--id"), ts.first_mut()) {
                t["id"] = json!(id);
            }
            let ids: Vec<String> = ts.iter().map(|t| t["id"].as_str().unwrap_or("").to_string()).collect();
            for t in &ts {
                println!("{}", tx!("cli.trigger.condition", cond = format!("{} · {}", t["on"]["event"].as_str().unwrap_or(""), t["if"].as_str().unwrap_or(""))));
            }
            let ops = ts.into_iter().map(|t| op("add", "/triggers/-", Some(t))).collect();
            let label = if ids.len() > 1 {
                tx!("cli.label.triggers_added", ids = ids.join(", "), file = file, id = &ids[0])
            } else {
                tx!("cli.label.trigger_added", id = ids.join(", "), file = file)
            };
            commit(file, &doc, ops, &label, args);
            true
        }
        Some("remove") => {
            let file = need(args, 2, "cli.what.plan_file");
            let id = need(args, 3, "cli.what.trigger_id");
            let doc = load(file);
            commit(file, &doc, vec![op("remove", &format!("/triggers/{}", esc(id)), None)], &tx!("cli.label.trigger_removed", id = id), args);
            true
        }
        _ => false,
    }
}

fn cmd_history(cmd: &str, args: &[String]) {
    let file = need(args, 1, "cli.what.plan_file");
    let h = hitos_runtime::history::History::open(Path::new(file), lang()).unwrap_or_else(|e| fail(3, &e));
    match cmd {
        "history" => {
            let list = h.list();
            if list.is_empty() {
                println!("{}", tx!("cli.history.empty"));
            }
            for e in list {
                println!("{} {:>4} {} · {} · {}", if e["applied"] == true { " " } else { "↶" }, e["n"], e["at"].as_str().unwrap_or(""), e["by"].as_str().unwrap_or(""), e["label"].as_str().unwrap_or(""));
            }
        }
        _ => {
            let current = load(file);
            let mut clean = current.clone();
            clean.as_object_mut().map(|o| o.shift_remove("computed"));
            let force = has(args, "--force");
            let (doc, label) = if cmd == "undo" { h.undo(&clean, force) } else { h.redo(&clean, force) }.unwrap_or_else(|e| fail(1, &e));
            let (computed, _) = schedule_document(&doc, Options::default()).unwrap_or_else(|d| {
                print_diags(&d);
                fail(1, &tx!("cli.history.restored_has_errors"))
            });
            save(file, &computed);
            let what = if cmd == "undo" { tx!("cli.history.undone", label = label) } else { tx!("cli.history.redone", label = label) };
            println!("{}", tx!("cli.edit.finish", label = what, finish = computed["computed"]["finish"].as_str().unwrap_or("")));
        }
    }
}

/// Returns true if the command belongs to this module and has already run.
pub fn dispatch(cmd: &str, args: &[String]) -> bool {
    match cmd {
        "new" => cmd_new(args),
        "serve" | "abrir" => {
            crate::upgrade::check();
            crate::serve::run(args)
        }
        "show" => cmd_show(args),
        "add" => cmd_add(args),
        "set" => cmd_set(args),
        "remove" | "indent" | "outdent" | "move" | "link" | "unlink" | "assign" | "unassign" => cmd_simple(cmd, args),
        "progress" => cmd_progress(args),
        "resource" => cmd_resource(args),
        "calendar" => cmd_calendar(args),
        "baseline" => cmd_baseline(args),
        "level" => cmd_level(args),
        "trigger" => return cmd_trigger(args),
        "apply" => {
            let file = need(args, 1, "cli.what.plan_file");
            let src = need(args, 2, "cli.what.changes_file");
            let list = ops::parse_ops(&load(src)).unwrap_or_else(|e| failm(2, &e));
            commit(file, &load(file), list, &tx!("cli.label.changes_from", file = src), args);
        }
        "undo" | "redo" | "history" => cmd_history(cmd, args),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn festivos_desde_ics() {
        let ics = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20271225\r\nDTEND;VALUE=DATE:20271226\r\nSUMMARY:Navidad\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20270802\r\nDTEND;VALUE=DATE:20270807\r\nSUMMARY:Cierre de verano\r\nEND:VEVENT\r\nEND:VCALENDAR";
        // The reader lives in hitos-core; the CLI reuses it.
        let d = edit::ics_days(ics);
        assert_eq!(d[0], ("2027-12-25".into(), None, "Navidad".into()));
        assert_eq!(d[1], ("2027-08-02".into(), Some("2027-08-06".into()), "Cierre de verano".into()));
    }

    #[test]
    fn tipos_de_elemento_en_tres_idiomas() {
        for (w, k) in [("tarea", "task"), ("Task", "task"), ("Vorgang", "task"), ("hito", "milestone"), ("MILESTONE", "milestone"),
            ("Meilenstein", "milestone"), ("resumen", "summary"), ("summary", "summary"), ("Sammelvorgang", "summary")] {
            assert_eq!(item_kind(w), Some(k), "{w}");
        }
        assert_eq!(item_kind("foo"), None);
    }

    #[test]
    fn signo_y_decimales_por_idioma() {
        assert_eq!(signed(1.5, Lang::Es), "+1,5");
        assert_eq!(signed(1.5, Lang::En), "+1.5");
        assert_eq!(signed(-2.0, Lang::De), "-2");
    }
}
