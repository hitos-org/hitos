// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Multiple projects: combine subprojects into a single graph and insert one project into another.
//!
//! A program references other files without copying them. `combine` produces a normal Hitos document:
//! each subproject is a level-1 summary task with id `<sub>` and its items go as `<sub>:<id>`.
//! The result is computed and viewed like any plan; the subproject files do not change.

use crate::calendar::{format_instant, parse_instant};
use crate::i18n::{Lang, Msg};
use crate::model::{parse_plan, Diagnostic};
use crate::msg;
use crate::ops::{esc, op};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Synthetic item that holds a subproject's own start.
pub const START_MARK: &str = "^inicio";

fn diag(code: &'static str, severity: &'static str, path: impl Into<String>, msg: Msg) -> Diagnostic {
    Diagnostic { code, severity, path: path.into(), msg }
}

fn pre(sub: &str, id: &str) -> String {
    format!("{sub}:{id}")
}

fn list<'a>(doc: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    doc.get(key).and_then(Value::as_array).into_iter().flatten()
}

fn instant(v: &Value) -> Option<i64> {
    v.as_str().and_then(parse_instant).map(|x| x.0)
}

fn without_id(v: &Value) -> Value {
    let mut v = v.clone();
    if let Some(o) = v.as_object_mut() {
        o.shift_remove("id");
    }
    v
}

/// Definition of each calendar of a document; `None` is the implicit standard one.
fn calendar_defs(doc: &Value) -> BTreeMap<String, Option<Value>> {
    let mut m: BTreeMap<String, Option<Value>> = BTreeMap::new();
    m.insert("standard".into(), None);
    for c in list(doc, "calendars") {
        if let Some(id) = c["id"].as_str() {
            m.insert(id.into(), Some(without_id(c)));
        }
    }
    m
}

/// Leaves (tasks and milestones) with some internal predecessor, counting relations to summary tasks.
fn with_internal_pred(doc: &Value) -> BTreeSet<String> {
    let mut kids: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for it in list(doc, "items") {
        if let (Some(id), Some(p)) = (it["id"].as_str(), it["parent"].as_str()) {
            kids.entry(p).or_default().push(id);
        }
    }
    let mut out = BTreeSet::new();
    for l in list(doc, "links").filter(|l| l["strength"] != "info") {
        let mut stack = vec![l["to"].as_str().unwrap_or("")];
        let mut guard = 0;
        while let Some(x) = stack.pop() {
            out.insert(x.to_string());
            stack.extend(kids.get(x).into_iter().flatten());
            guard += 1;
            if guard > 100_000 {
                break;
            }
        }
    }
    out
}

struct Sub<'a> {
    id: String,
    entry: &'a Value,
    doc: Option<&'a Value>,
    /// First working instant of the subproject, with its own calendar.
    first: i64,
}

/// Combines a program and its subprojects (`None` if it could not be read) into a single computable document.
///
/// Own start: the combined plan starts at the earliest start. A subproject that starts
/// later gets a milestone `<sub>:^inicio` with an SNET constraint on its date, linked to its items
/// without internal predecessor; so nothing of it starts before its date and the rest of the graph is untouched.
/// `lang` is the language of the generated names (start milestones, outdated tasks).
pub fn combine(program: &Value, subs: &[(String, Option<Value>)], lang: Lang) -> Result<(Value, Vec<Diagnostic>), Vec<Diagnostic>> {
    let mut errs = Vec::new();
    let mut d = Vec::new();
    let project = &program["project"];
    let Some(prog_start) = instant(&project["start"]) else {
        return Err(vec![diag("HIT-M010", "error", "/project/start", msg!("program.needs_start"))]);
    };
    let entries: Vec<&Value> = list(program, "subprojects").collect();
    if entries.is_empty() {
        errs.push(diag("HIT-M010", "error", "/subprojects", msg!("program.no_subprojects")));
    }
    let mut ids = BTreeSet::new();
    let mut parts: Vec<Sub> = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        let path = format!("/subprojects/{i}");
        let id = e["id"].as_str().unwrap_or("");
        if id.is_empty() || id.contains([':', '/', '~']) {
            errs.push(diag("HIT-M010", "error", format!("{path}/id"), msg!("program.bad_sub_id", id = format!("{id:?}"))));
            continue;
        }
        if !ids.insert(id) {
            errs.push(diag("HIT-M010", "error", format!("{path}/id"), msg!("program.duplicate_sub", id = id)));
            continue;
        }
        let doc = subs.iter().find(|s| s.0 == id).and_then(|s| s.1.as_ref());
        let mut first = 0;
        match doc {
            Some(doc) if doc.get("subprojects").is_some() => {
                errs.push(diag("HIT-M012", "error", path, msg!("program.nested_program", id = id)));
            }
            Some(doc) => {
                let (plan, diags) = parse_plan(doc);
                if let Some(p) = plan {
                    first = p.calendars[&p.calendar].next_work(p.start);
                }
                for x in diags.into_iter().filter(Diagnostic::is_error) {
                    errs.push(x.within(msg!("program.in_sub", id = id)));
                }
            }
            None => {
                let lk = &e["lastKnown"];
                match (instant(&lk["start"]), instant(&lk["finish"])) {
                    (Some(s), Some(f)) if s <= f => d.push(diag("HIT-M001", "warning", path.clone(),
                        msg!("program.stale", id = id, start = lk["start"].as_str().unwrap_or(""), finish = lk["finish"].as_str().unwrap_or("")))),
                    _ => errs.push(diag("HIT-M011", "error", path.clone(),
                        msg!("program.unavailable", id = id, source = e["source"].as_str().unwrap_or("-")))),
                }
            }
        }
        parts.push(Sub { id: id.to_string(), entry: e, doc, first });
    }
    if !errs.is_empty() {
        return Err(errs);
    }

    // Calendars: an id that all define the same way is shared; if they differ, each version gets a prefix.
    let mut versions: BTreeMap<String, Vec<(String, Option<Value>)>> = BTreeMap::new();
    for p in &parts {
        if let Some(doc) = p.doc {
            for (c, v) in calendar_defs(doc) {
                versions.entry(c).or_default().push((p.id.clone(), v));
            }
        }
    }
    let shared: BTreeSet<String> = versions.iter().filter(|(_, v)| v.windows(2).all(|w| w[0].1 == w[1].1)).map(|(k, _)| k.clone()).collect();
    let cal_id = |sub: &str, c: &str| -> String {
        let builtin = versions.get(c).and_then(|v| v.iter().find(|x| x.0 == sub)).is_some_and(|x| x.1.is_none());
        if shared.contains(c) || builtin {
            c.to_string()
        } else {
            pre(sub, c)
        }
    };
    let mut calendars: Vec<Value> = Vec::new();
    for (c, vs) in &versions {
        for (sub, v) in vs {
            let Some(v) = v else { continue };
            let id = cal_id(sub, c);
            if calendars.iter().any(|x| x["id"] == id.as_str()) {
                continue;
            }
            let mut v = v.clone();
            v.as_object_mut().unwrap().insert("id".into(), json!(id));
            calendars.push(v);
        }
    }
    calendars.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    let sub_cal = |p: &Sub| -> String {
        let doc = p.doc.unwrap();
        cal_id(&p.id, doc["project"]["calendar"].as_str().unwrap_or("standard"))
    };
    let default_cal = parts.iter().find(|p| p.doc.is_some()).map_or("standard".to_string(), |p| sub_cal(p));

    let mut start = prog_start;
    let mut start_text = project["start"].as_str().unwrap_or("").to_string();
    for p in &parts {
        let s = match p.doc {
            Some(doc) => &doc["project"]["start"],
            None => &p.entry["lastKnown"]["start"],
        };
        if let Some(t) = instant(s).filter(|t| *t < start) {
            start = t;
            start_text = s.as_str().unwrap().to_string();
        }
    }

    let mut items: Vec<Value> = Vec::new();
    let mut links: Vec<Value> = Vec::new();
    let mut assignments: Vec<Value> = Vec::new();
    let mut resources: Vec<(Value, String)> = Vec::new();
    let mut baseline_items = Map::new();
    let mut status_dates: Vec<(String, i64, String)> = Vec::new();
    let mut currency: Option<Value> = None;
    let mut stale: Vec<(String, String, i64)> = Vec::new();

    for p in &parts {
        let s = &p.id;
        let Some(doc) = p.doc else {
            let lk = &p.entry["lastKnown"];
            let name = lk["name"].as_str().or(p.entry["name"].as_str()).unwrap_or(s);
            stale.push((s.clone(), lk["start"].as_str().unwrap().to_string(), instant(&lk["finish"]).unwrap()));
            let mut it = json!({"id": s, "type": "task", "name": msg!("program.stale_name", name = name).render(lang),
                "constraint": {"type": "MSO", "date": lk["start"]}, "stale": true});
            if let Some(src) = p.entry["source"].as_str() {
                it["source"] = json!(src);
            }
            items.push(it);
            continue;
        };
        let pj = &doc["project"];
        let name = pj["name"].as_str().or(p.entry["name"].as_str()).unwrap_or(s);
        let mut summary = json!({"id": s, "type": "summary", "name": name});
        if let Some(src) = p.entry["source"].as_str() {
            summary["source"] = json!(src);
        }
        items.push(summary);
        let own_cal = sub_cal(p);
        if instant(&pj["start"]).unwrap() > start {
            let mark = pre(s, START_MARK);
            items.push(json!({"id": mark, "type": "milestone", "name": msg!("program.start_of", name = name).render(lang), "parent": s,
                "constraint": {"type": "SNET", "date": format_instant(p.first)}}));
            let has_pred = with_internal_pred(doc);
            for it in list(doc, "items") {
                let id = it["id"].as_str().unwrap_or("");
                if it["type"] != "summary" && !has_pred.contains(id) {
                    links.push(json!({"from": mark, "to": pre(s, id), "type": "FS"}));
                }
            }
        }
        for it in list(doc, "items") {
            let mut x = it.clone();
            let o = x.as_object_mut().unwrap();
            o.insert("id".into(), json!(pre(s, it["id"].as_str().unwrap())));
            o.insert("parent".into(), json!(it["parent"].as_str().map_or(s.clone(), |q| pre(s, q))));
            match it["calendar"].as_str() {
                Some(c) => {
                    o.insert("calendar".into(), json!(cal_id(s, c)));
                }
                None if it["type"] != "summary" && own_cal != default_cal => {
                    o.insert("calendar".into(), json!(own_cal));
                }
                None => {}
            }
            items.push(x);
        }
        for l in list(doc, "links") {
            let mut x = l.clone();
            x["from"] = json!(pre(s, l["from"].as_str().unwrap_or("")));
            x["to"] = json!(pre(s, l["to"].as_str().unwrap_or("")));
            if let Some(c) = l["lagCalendar"].as_str() {
                x["lagCalendar"] = json!(cal_id(s, c));
            }
            links.push(x);
        }
        for a in list(doc, "assignments") {
            let mut x = a.clone();
            x["task"] = json!(pre(s, a["task"].as_str().unwrap_or("")));
            assignments.push(x);
        }
        // Same id, same resource: so the load sums across all projects.
        for r in list(doc, "resources") {
            let mut x = r.clone();
            if let Some(c) = r["calendar"].as_str() {
                x["calendar"] = json!(cal_id(s, c));
            }
            let rid = r["id"].as_str().unwrap_or("");
            match resources.iter().find(|(y, _)| y["id"] == rid) {
                Some((y, first)) if *y != x => d.push(diag("HIT-M002", "warning", format!("/resources/{rid}"),
                    msg!("program.resource_differs", resource = rid, sub = s, first = first))),
                Some(_) => {}
                None => resources.push((x, s.clone())),
            }
        }
        if let Some(bid) = pj["baseline"].as_str() {
            if let Some(b) = list(doc, "baselines").find(|b| b["id"] == bid) {
                for (k, v) in b["items"].as_object().into_iter().flatten() {
                    baseline_items.insert(pre(s, k), v.clone());
                }
            }
        }
        if let Some(t) = instant(&pj["statusDate"]) {
            status_dates.push((s.clone(), t, pj["statusDate"].as_str().unwrap().to_string()));
        }
        if currency.is_none() && pj["currency"].is_string() {
            currency = Some(pj["currency"].clone());
        }
        if doc.get("triggers").and_then(Value::as_array).is_some_and(|t| !t.is_empty()) {
            d.push(diag("HIT-M004", "info", format!("/subprojects/{s}"), msg!("program.triggers_not_combined", sub = s)));
        }
    }

    // Program relations: `sub:id`. Those of an unavailable subproject go to its fixed task.
    for (i, l) in list(program, "links").enumerate() {
        let path = format!("/links/{i}");
        let mut x = l.clone();
        for end in ["from", "to"] {
            let refr = l[end].as_str().unwrap_or("");
            let Some((s, id)) = refr.split_once(':') else {
                errs.push(diag("HIT-M013", "error", format!("{path}/{end}"), msg!("program.expected_ref", value = format!("{refr:?}"))));
                continue;
            };
            match parts.iter().find(|p| p.id == s) {
                None => errs.push(diag("HIT-M013", "error", format!("{path}/{end}"), msg!("program.missing_sub", id = s))),
                // An old date must neither push nor be pushed: the relation stays informative.
                Some(Sub { doc: None, .. }) => {
                    x[end] = json!(s);
                    x["strength"] = json!("info");
                }
                Some(Sub { doc: Some(doc), .. }) => {
                    if !list(doc, "items").any(|it| it["id"] == id) {
                        errs.push(diag("HIT-M013", "error", format!("{path}/{end}"), msg!("program.sub_missing_item", sub = s, id = id)));
                    }
                }
            }
        }
        links.push(x);
    }
    if !errs.is_empty() {
        return Err(errs);
    }

    let mut pj = json!({"id": project["id"], "name": project["name"], "start": start_text});
    if pj["id"].is_null() {
        pj.as_object_mut().unwrap().shift_remove("id");
    }
    if pj["name"].is_null() {
        pj.as_object_mut().unwrap().shift_remove("name");
    }
    if default_cal != "standard" {
        pj["calendar"] = json!(default_cal);
    }
    // Status date: the program's; if none, the subprojects' if they match, or the most recent.
    if project["statusDate"].is_string() {
        pj["statusDate"] = project["statusDate"].clone();
    } else if let Some(latest) = status_dates.iter().max_by_key(|x| x.1) {
        if status_dates.iter().any(|x| x.1 != latest.1) {
            d.push(diag("HIT-M003", "warning", "/project/statusDate",
                msg!("program.status_dates_differ", date = &latest.2, sub = &latest.0)));
        }
        pj["statusDate"] = json!(latest.2);
    }
    if let Some(c) = currency {
        pj["currency"] = c;
    }
    let mut out = json!({"hitos": "0.1", "project": pj});
    if !calendars.is_empty() {
        out["calendars"] = json!(calendars);
    }

    // The fixed task lasts what it measured with the program's calendar: its finish is again the known one.
    if !stale.is_empty() {
        let probe = json!({"hitos": "0.1", "project": out["project"], "calendars": out.get("calendars").cloned().unwrap_or(json!([])), "items": []});
        let cal = parse_plan(&probe).0.map(|p| p.calendars[&p.calendar].clone()).unwrap_or_else(|| crate::calendar::Calendar::standard("standard"));
        for (s, st, fin) in &stale {
            let st = instant(&json!(st)).unwrap();
            let m = cal.work_between(cal.next_work(st), *fin).max(0);
            if let Some(it) = items.iter_mut().find(|x| x["id"] == s.as_str()) {
                it["duration"] = json!(format!("PT{m}M"));
            }
        }
    }
    out["items"] = json!(items);
    out["links"] = json!(links);
    if !resources.is_empty() {
        out["resources"] = json!(resources.into_iter().map(|x| x.0).collect::<Vec<_>>());
    }
    if !assignments.is_empty() {
        out["assignments"] = json!(assignments);
    }
    if !baseline_items.is_empty() {
        out["baselines"] = json!([{"id": "programa", "name": crate::i18n::t(lang, "program.baseline_name"), "items": baseline_items}]);
        out["project"]["baseline"] = json!("programa");
    }
    Ok((out, d))
}

/// Copies `other` as a summary task into `target` (or under `under`). Returns the operations of the
/// transaction and a report of what was adapted or discarded. Clashing ids get `prefix`.
pub fn insert(target: &Value, other: &Value, under: Option<&str>, prefix: Option<&str>) -> Result<(Vec<Value>, Vec<Msg>), Msg> {
    if other.get("subprojects").is_some() {
        return Err(msg!("program.insert_program"));
    }
    let (_, diags) = parse_plan(other);
    if let Some(e) = diags.iter().find(|x| x.is_error()) {
        return Err(msg!("program.insert_invalid", code = e.code, path = &e.path, message = e.msg.clone()));
    }
    let mut report = Vec::new();
    let short = other["project"]["id"].as_str().filter(|s| !s.is_empty()).unwrap_or("otro");
    let prefix = prefix.map(String::from).unwrap_or_else(|| format!("{short}."));
    let ids_of = |doc: &Value| -> BTreeSet<String> { list(doc, "items").filter_map(|x| x["id"].as_str().map(String::from)).collect() };
    let mine = ids_of(target);
    let theirs = ids_of(other);
    if let Some(u) = under {
        match list(target, "items").find(|x| x["id"] == u) {
            None => return Err(msg!("program.not_in_target", id = u)),
            Some(x) if x["type"] != "summary" => return Err(msg!("edit.not_summary", id = u)),
            _ => {}
        }
    }

    let mut map: BTreeMap<String, String> = BTreeMap::new();
    let mut renamed = 0;
    for id in &theirs {
        let new = if mine.contains(id) { format!("{prefix}{id}") } else { id.clone() };
        if new != *id {
            if mine.contains(&new) || theirs.contains(&new) {
                return Err(msg!("program.prefix_clash", id = id, new = &new));
            }
            renamed += 1;
        }
        map.insert(id.clone(), new);
    }
    if renamed > 0 {
        report.push(msg!("program.renamed", n = renamed, prefix = &prefix));
    }
    let used: BTreeSet<&String> = mine.iter().chain(map.values()).collect();
    let mut root = short.to_string();
    let mut n = 2;
    while used.contains(&root) {
        root = format!("{short}-{n}");
        n += 1;
    }
    let mid = |id: &str| map.get(id).cloned().unwrap_or_else(|| id.to_string());

    // Calendars: same definition, reused; different, added with a prefix.
    let mut ops = Vec::new();
    let tcals = calendar_defs(target);
    let mut cmap: BTreeMap<String, String> = BTreeMap::new();
    for (c, v) in calendar_defs(other) {
        let Some(v) = v else {
            cmap.insert(c.clone(), c);
            continue;
        };
        let new = match tcals.get(&c) {
            Some(Some(t)) if *t == v => c.clone(),
            None => c.clone(),
            Some(_) => format!("{prefix}{c}"),
        };
        if new != c {
            report.push(msg!("program.calendar_renamed", id = &c, new = &new));
        }
        if !tcals.contains_key(&new) {
            let mut x = v.clone();
            x["id"] = json!(new);
            ops.push(op("add", "/calendars/-", Some(x)));
        }
        cmap.insert(c, new);
    }
    let cid = |c: &str| cmap.get(c).cloned().unwrap_or_else(|| c.to_string());
    let their_cal = cid(other["project"]["calendar"].as_str().unwrap_or("standard"));
    let my_cal = target["project"]["calendar"].as_str().unwrap_or("standard").to_string();

    for r in list(other, "resources") {
        let rid = r["id"].as_str().unwrap_or("");
        let mut x = r.clone();
        if let Some(c) = r["calendar"].as_str() {
            x["calendar"] = json!(cid(c));
        }
        match list(target, "resources").find(|y| y["id"] == rid) {
            Some(y) if *y != x => report.push(msg!("program.resource_kept", id = rid)),
            Some(_) => {}
            None => ops.push(op("add", "/resources/-", Some(x))),
        }
    }

    let name = other["project"]["name"].as_str().unwrap_or(short);
    let mut first = op("add", "/items/-", Some(json!({"id": root, "type": "summary", "name": name})));
    if let Some(u) = under {
        first["value"]["parent"] = json!(u);
    }
    ops.push(first);
    let mut prev = root.clone();
    for it in list(other, "items") {
        let mut x = it.clone();
        let id = mid(it["id"].as_str().unwrap_or(""));
        x["id"] = json!(id);
        x["parent"] = json!(it["parent"].as_str().map_or(root.clone(), mid));
        match it["calendar"].as_str() {
            Some(c) => x["calendar"] = json!(cid(c)),
            None if it["type"] != "summary" && their_cal != my_cal => x["calendar"] = json!(their_cal),
            None => {}
        }
        let mut o = op("add", "/items/-", Some(x));
        o["after"] = json!(prev);
        ops.push(o);
        prev = id;
    }
    for l in list(other, "links") {
        let (f, t) = (mid(l["from"].as_str().unwrap_or("")), mid(l["to"].as_str().unwrap_or("")));
        let mut x = l.clone();
        let o = x.as_object_mut().unwrap();
        o.shift_remove("from");
        o.shift_remove("to");
        if let Some(c) = l["lagCalendar"].as_str() {
            o.insert("lagCalendar".into(), json!(cid(c)));
        }
        ops.push(op("add", &format!("/links/{}/{}", esc(&f), esc(&t)), Some(x)));
    }
    for a in list(other, "assignments") {
        let (t, r) = (mid(a["task"].as_str().unwrap_or("")), a["resource"].as_str().unwrap_or(""));
        let mut x = a.clone();
        let o = x.as_object_mut().unwrap();
        o.shift_remove("task");
        o.shift_remove("resource");
        ops.push(op("add", &format!("/assignments/{}/{}", esc(&t), esc(r)), Some(x)));
    }

    let count = |k: &str| list(other, k).count();
    if count("baselines") > 0 {
        report.push(msg!("program.dropped_baselines", n = count("baselines")));
    }
    if count("triggers") > 0 {
        report.push(msg!("program.dropped_triggers", n = count("triggers")));
    }
    if count("views") > 0 {
        report.push(msg!("program.dropped_views", n = count("views")));
    }
    if let (Some(a), Some(b)) = (instant(&other["project"]["start"]), instant(&target["project"]["start"])) {
        if a != b {
            report.push(msg!("program.start_not_kept", date = other["project"]["start"].as_str().unwrap_or("")));
        }
    }
    report.push(msg!("program.inserted", root = &root, items = theirs.len(), links = count("links"), assignments = count("assignments")));
    Ok((ops, report))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(id: &str, start: &str, items: Value, links: Value) -> Value {
        json!({"hitos": "0.1", "project": {"id": id, "name": id.to_uppercase(), "start": start}, "items": items, "links": links})
    }

    fn program() -> Value {
        json!({"hitos": "0.1", "project": {"id": "p", "name": "P", "start": "2027-01-04"},
            "subprojects": [{"id": "a", "source": "a.hitos"}, {"id": "b", "source": "b.hitos"}], "links": []})
    }

    #[test]
    fn sin_ultima_fecha_conocida_es_error() {
        let a = plan("a", "2027-01-04", json!([{"id": "T", "type": "task", "duration": "P1D"}]), json!([]));
        let e = combine(&program(), &[("a".into(), Some(a)), ("b".into(), None)], Lang::Es).unwrap_err();
        assert_eq!(e[0].code, "HIT-M011");
    }

    #[test]
    fn un_programa_no_es_subproyecto() {
        let a = plan("a", "2027-01-04", json!([{"id": "T", "type": "task", "duration": "P1D"}]), json!([]));
        let e = combine(&program(), &[("a".into(), Some(a)), ("b".into(), Some(program()))], Lang::Es).unwrap_err();
        assert_eq!(e[0].code, "HIT-M012");
    }

    #[test]
    fn relacion_a_elemento_inexistente() {
        let a = plan("a", "2027-01-04", json!([{"id": "T", "type": "task", "duration": "P1D"}]), json!([]));
        let mut p = program();
        p["links"] = json!([{"from": "a:X", "to": "b:T"}]);
        let e = combine(&p, &[("a".into(), Some(a.clone())), ("b".into(), Some(a))], Lang::Es).unwrap_err();
        assert_eq!(e[0].code, "HIT-M013");
    }

    #[test]
    fn calendarios_iguales_se_comparten_y_distintos_llevan_prefijo() {
        let cal = |h: &str| json!([{"id": "obra", "shifts": [h]}]);
        let mut a = plan("a", "2027-01-04", json!([{"id": "T", "type": "task", "duration": "P1D", "calendar": "obra"}]), json!([]));
        let mut b = a.clone();
        a["calendars"] = cal("08:00-16:00");
        b["calendars"] = cal("08:00-16:00");
        let (o, _) = combine(&program(), &[("a".into(), Some(a.clone())), ("b".into(), Some(b.clone()))], Lang::Es).unwrap();
        assert_eq!(o["calendars"].as_array().unwrap().len(), 1);
        b["calendars"] = cal("07:00-15:00");
        let (o, _) = combine(&program(), &[("a".into(), Some(a)), ("b".into(), Some(b))], Lang::Es).unwrap();
        let ids: Vec<&str> = o["calendars"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["a:obra", "b:obra"]);
        assert_eq!(o["items"][1]["calendar"], "a:obra");
    }

    #[test]
    fn recurso_con_definiciones_distintas_avisa_y_usa_la_primera() {
        let mut a = plan("a", "2027-01-04", json!([{"id": "T", "type": "task", "duration": "P1D"}]), json!([]));
        let mut b = a.clone();
        a["resources"] = json!([{"id": "ana", "name": "Ana"}]);
        b["resources"] = json!([{"id": "ana", "name": "Ana", "maxUnits": 2}]);
        let (o, d) = combine(&program(), &[("a".into(), Some(a)), ("b".into(), Some(b))], Lang::Es).unwrap();
        assert_eq!(o["resources"], json!([{"id": "ana", "name": "Ana"}]));
        assert!(d.iter().any(|x| x.code == "HIT-M002"));
    }

    #[test]
    fn insertar_bajo_un_resumen_con_prefijo_propio() {
        let t = plan("t", "2027-01-04", json!([{"id": "F", "type": "summary"}, {"id": "A", "type": "task", "duration": "P1D", "parent": "F"}]), json!([]));
        let mut o = plan("o", "2027-01-04", json!([{"id": "A", "type": "task", "duration": "P1D"}, {"id": "B", "type": "task", "duration": "P1D"}]),
            json!([{"from": "A", "to": "B", "type": "FS"}]));
        o["triggers"] = json!([{"id": "x"}]);
        let (ops, rep) = insert(&t, &o, Some("F"), Some("Q.")).unwrap();
        let d = crate::ops::apply(&t, &ops).unwrap();
        let ids: Vec<&str> = d["items"].as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["F", "A", "o", "Q.A", "B"]);
        assert_eq!(d["items"][2]["parent"], "F");
        assert_eq!(d["links"][0], json!({"type": "FS", "from": "Q.A", "to": "B"}));
        assert!(rep.iter().any(|r| r.render(Lang::Es).contains("triggers")));
        assert!(insert(&t, &o, Some("A"), None).is_err());
    }
}
