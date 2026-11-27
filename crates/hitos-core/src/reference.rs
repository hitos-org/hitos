// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! References between projects (§5.5): see other plans inside your own and link to their published milestones.
//!
//! The plan stores in `references[].cache` what it last saw of each referenced plan. Computing
//! uses that cache, or the freshly read plan if the host program passes it: the core reads no files.
//! Items from another plan enter as fixed-date tasks (`<proyecto>:<id>`, MSO with a
//! continuous calendar) under a summary task `<proyecto>`, and only in the computation: the user's document
//! never contains them. A relation with `<proyecto>#<clave>` is translated to the item publishing that key.

use crate::calendar::parse_instant;
use crate::model::{parse_plan, Diagnostic, LinkType};
use crate::msg;
use crate::schedule::{schedule, Options};
use serde_json::{json, Map, Value};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// Continuous calendar for items of other plans: their duration is elapsed time.
const FIXED_CAL: &str = "^externo";
const BAD_KEY: [char; 4] = [':', '#', '/', '~'];

fn list<'a>(doc: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    doc.get(key).and_then(Value::as_array).into_iter().flatten()
}

fn instant(v: &Value) -> Option<i64> {
    v.as_str().and_then(parse_instant).map(|x| x.0)
}

/// Does the document need to resolve references to be computed?
pub fn uses_references(doc: &Value) -> bool {
    list(doc, "references").next().is_some()
        || list(doc, "links").any(|l| [&l["from"], &l["to"]].iter().any(|e| e.as_str().is_some_and(|s| s.contains('#'))))
}

/// Valid published keys of a plan: `key` → `id`. Invalid or repeated ones give `HIT-M021`.
pub fn published(doc: &Value, d: &mut Vec<Diagnostic>) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (i, it) in list(doc, "items").enumerate() {
        let p = &it["publish"];
        if p.is_null() {
            continue;
        }
        let id = it["id"].as_str().unwrap_or("");
        let key = p["key"].as_str().unwrap_or("");
        let path = format!("/items/{i}/publish");
        if key.is_empty() || key.contains(BAD_KEY) || !matches!(p["as"].as_str(), Some("delivers" | "needs")) {
            d.push(Diagnostic::error("HIT-M021", path, msg!("ref.bad_publish", id = id, key = key)));
        } else if out.contains_key(key) {
            d.push(Diagnostic::error("HIT-M021", path, msg!("ref.duplicate_key", id = id, key = key)));
        } else {
            out.insert(key.to_string(), id.to_string());
        }
    }
    out
}

/// What another plan sees of this one (`references[].cache` without `readAt`): its name and the
/// visible items with their computed dates: all (`share: full`, default) or, with `share: published`,
/// only the published ones and the summary tasks containing them. Never costs, resources, emails or notes. This plan is computed with
/// its own cache, without following its references.
pub fn view(doc: &Value) -> Result<Value, Vec<Diagnostic>> {
    let (out, _) = crate::schedule::schedule_document(doc, Options::default())?;
    let mut d = Vec::new();
    let keys: BTreeSet<String> = published(doc, &mut d).into_values().collect();
    let items: Vec<&Value> = list(doc, "items").collect();
    let parent: BTreeMap<&str, &str> = items.iter().filter_map(|it| Some((it["id"].as_str()?, it["parent"].as_str()?))).collect();
    let full = doc["project"]["share"] != "published";
    let mut visible: BTreeSet<&str> = BTreeSet::new();
    for it in &items {
        let Some(id) = it["id"].as_str() else { continue };
        if full || keys.contains(id) {
            let mut x = Some(id);
            while let Some(y) = x {
                if !visible.insert(y) {
                    break;
                }
                x = parent.get(y).copied();
            }
        }
    }
    // A summary task without visible children is shown as a task with its dates.
    let with_kids: BTreeSet<&str> = visible.iter().filter_map(|id| parent.get(id).copied()).collect();
    let mut shown = Vec::new();
    for it in &items {
        let Some(id) = it["id"].as_str().filter(|id| visible.contains(id)) else { continue };
        let c = &out["computed"]["items"][id];
        let kind = match it["type"].as_str().unwrap_or("task") {
            "summary" if !with_kids.contains(id) => "task",
            k => k,
        };
        let mut v = Map::new();
        v.insert("id".into(), json!(id));
        v.insert("type".into(), json!(kind));
        for k in ["name", "parent"] {
            if let Some(x) = it[k].as_str() {
                if k != "parent" || visible.contains(x) {
                    v.insert(k.into(), json!(x));
                }
            }
        }
        v.insert("start".into(), c["start"].clone());
        v.insert("finish".into(), c["finish"].clone());
        if let Some(p) = it["percentComplete"].as_f64() {
            v.insert("percentComplete".into(), json!(p));
        }
        if keys.contains(id) {
            v.insert("publish".into(), json!({"key": it["publish"]["key"], "as": it["publish"]["as"]}));
        }
        shown.push(Value::Object(v));
    }
    let mut res = json!({"items": shown});
    if let Some(n) = doc["project"]["name"].as_str() {
        res["name"] = json!(n);
    }
    // Start and finish of the whole plan: so it shows even if it publishes nothing.
    let starts = list(doc, "items").filter_map(|i| out["computed"]["items"][i["id"].as_str()?]["start"].as_str().map(String::from)).min();
    if let (Some(s), Some(f)) = (starts, out["computed"]["finish"].as_str()) {
        res["start"] = json!(s);
        res["finish"] = json!(f);
    }
    Ok(res)
}

struct Ref {
    /// Local short name of the reference (`references[].id`): the one in `<nombre>#<clave>` and `<nombre>:<id>`.
    project: String,
    /// What is shown: the freshly read plan or the cache.
    seen: Value,
    /// The previous cache, for links whose key is no longer published.
    old: Value,
    /// The cache is shown because the plan could not be read or was invalid.
    stale: bool,
}

/// One end of a relation: own, `<referencia>#<clave>` (published), `<referencia>:<id>`
/// (any visible item) or a form not allowed in a plan.
enum End<'a> {
    Own(&'a str),
    Key(&'a str, &'a str),
    Id(&'a str, &'a str),
    Bad,
}

impl End<'_> {
    fn external(&self) -> bool {
        matches!(self, End::Key(..) | End::Id(..))
    }
}

/// `refs`: short names of the declared references (an own id may also contain ":").
fn end<'a>(s: &'a str, refs: &BTreeSet<&str>) -> End<'a> {
    match s.split_once('#') {
        Some((p, k)) if !p.is_empty() && !k.is_empty() && !k.contains('#') => End::Key(p, k),
        Some(_) => End::Bad,
        None => match s.split_once(':') {
            Some((p, x)) if refs.contains(p) && !x.is_empty() => End::Id(p, x),
            _ => End::Own(s),
        },
    }
}

/// Computable document: the plan with the visible items of each reference appended at the end and
/// the `<proyecto>#<clave>` relations translated. Also returns, for each relation of the
/// result, its position in the original plan, to map diagnostics back to their place.
fn resolve(doc: &Value, loaded: &BTreeMap<String, Option<Value>>, d: &mut Vec<Diagnostic>) -> (Value, Vec<usize>, Vec<Ref>) {
    let own: BTreeSet<&str> = list(doc, "items").filter_map(|i| i["id"].as_str()).collect();
    published(doc, d);
    let mut refs: Vec<Ref> = Vec::new();
    for (i, r) in list(doc, "references").enumerate() {
        let path = format!("/references/{i}");
        // `id` is the local short name; `project`, the other plan's `project.id`, which identifies it.
        let p = r["id"].as_str().unwrap_or("");
        let global = r["project"].as_str().unwrap_or("");
        if p.is_empty() || p.contains(BAD_KEY) || own.contains(p) || refs.iter().any(|x| x.project == p) {
            d.push(Diagnostic::error("HIT-M020", format!("{path}/id"), msg!("ref.bad_project", project = p)));
            continue;
        }
        if global.is_empty() {
            d.push(Diagnostic::error("HIT-M020", format!("{path}/project"), msg!("ref.no_project_id", project = p)));
            continue;
        }
        let old = r["cache"].clone();
        let from_cache = |d: &mut Vec<Diagnostic>, why: crate::i18n::Msg| -> Option<(Value, bool)> {
            if old["items"].is_array() {
                d.push(Diagnostic::warning("HIT-M001", path.clone(), msg!("ref.stale", project = p, why = why, readAt = old["readAt"].as_str().unwrap_or("-"))));
                Some((old.clone(), true))
            } else {
                d.push(Diagnostic::error("HIT-M011", path.clone(), msg!("ref.unavailable", project = p, source = r["source"].as_str().unwrap_or("-"))));
                None
            }
        };
        let seen = match loaded.get(p) {
            // Without reading the file (the viewer, another machine): the cache is used as is.
            None if old["items"].is_array() => Some((old.clone(), false)),
            None => from_cache(d, msg!("ref.why_not_read")),
            Some(None) => from_cache(d, msg!("ref.why_unreadable")),
            Some(Some(x)) if x["project"]["id"].as_str() != Some(global) => {
                d.push(Diagnostic::error("HIT-M020", format!("{path}/source"), msg!("ref.other_project", project = p, found = x["project"]["id"].as_str().unwrap_or("-"))));
                from_cache(d, msg!("ref.why_other"))
            }
            Some(Some(x)) => match view(x) {
                Ok(v) => Some((v, false)),
                Err(_) => from_cache(d, msg!("ref.why_invalid")),
            },
        };
        if let Some((seen, stale)) = seen {
            refs.push(Ref { project: p.to_string(), seen, old, stale });
        }
    }

    let mut out = doc.clone();
    let mut items: Vec<Value> = list(doc, "items").cloned().collect();
    let mut added: BTreeSet<String> = BTreeSet::new();
    let fixed = |r: &Ref, x: &Value, broken: bool| -> Option<Value> {
        let id = x["id"].as_str()?;
        let (s, f) = (instant(&x["start"])?, instant(&x["finish"])?);
        let kind = x["type"].as_str().unwrap_or("task");
        let mut v = json!({"id": format!("{}:{id}", r.project), "type": kind,
            "parent": x["parent"].as_str().map_or(r.project.clone(), |q| format!("{}:{q}", r.project)),
            "ref": {"plan": r.project, "id": id}});
        if let Some(n) = x["name"].as_str() {
            v["name"] = json!(n);
        }
        if let Some(pc) = x["percentComplete"].as_f64() {
            v["ref"]["percentComplete"] = json!(pc);
        }
        if let Some(k) = x["publish"]["key"].as_str() {
            v["ref"]["key"] = json!(k);
            v["ref"]["as"] = x["publish"]["as"].clone();
        }
        if broken || x["gone"] == true {
            v["ref"]["broken"] = json!(true);
        }
        if kind != "summary" {
            v["calendar"] = json!(FIXED_CAL);
            v["constraint"] = json!({"type": "MSO", "date": x["start"]});
            v["duration"] = json!(if kind == "milestone" { "PT0M".to_string() } else { format!("PT{}M", f - s) });
        }
        Some(v)
    };
    for r in &refs {
        let shown: Vec<&Value> = list(&r.seen, "items").collect();
        if shown.is_empty() {
            // Publishes nothing: a bar with the start and finish of the whole plan, so at least it shows.
            let x = json!({"id": "", "type": "task", "name": r.seen["name"].as_str().unwrap_or(&r.project), "start": r.seen["start"], "finish": r.seen["finish"]});
            if let Some(mut v) = fixed(r, &x, false) {
                v["id"] = json!(r.project);
                v.as_object_mut().map(|o| o.shift_remove("parent"));
                v["ref"]["id"] = Value::Null;
                v["ref"]["empty"] = json!(true);
                if let Some(t) = r.seen["readAt"].as_str() {
                    v["ref"]["readAt"] = json!(t);
                }
                added.insert(r.project.clone());
                items.push(v);
            }
            continue;
        }
        let mut sum = json!({"id": r.project, "type": "summary", "name": r.seen["name"].as_str().unwrap_or(&r.project), "ref": {"plan": r.project}});
        if let Some(t) = r.seen["readAt"].as_str() {
            sum["ref"]["readAt"] = json!(t);
        }
        items.push(sum);
        for x in shown {
            if let Some(v) = fixed(r, x, false) {
                added.insert(v["id"].as_str().unwrap_or("").to_string());
                items.push(v);
            }
        }
    }

    // Relations: only between an own item and one from a referenced plan (published or not).
    let names: BTreeSet<&str> = list(doc, "references").filter_map(|r| r["id"].as_str()).collect();
    let mut links = Vec::new();
    let mut map = Vec::new();
    for (i, l) in list(doc, "links").enumerate() {
        let path = format!("/links/{i}");
        let (a, b) = (l["from"].as_str().unwrap_or(""), l["to"].as_str().unwrap_or(""));
        let (ea, eb) = (end(a, &names), end(b, &names));
        // Any item, by its id: warn if it is not published (it is the other plan's internal planning).
        let by_id = |p: &str, x: &str, d: &mut Vec<Diagnostic>, items: &mut Vec<Value>| -> Option<String> {
            let r = refs.iter().find(|r| r.project == p)?;
            let find = |v: &Value| list(v, "items").find(|y| y["id"] == x).cloned();
            let id = format!("{p}:{x}");
            if let Some(y) = find(&r.seen) {
                if y["gone"] == true {
                    d.push(Diagnostic::warning("HIT-M024", path.clone(), msg!("ref.broken_item", project = p, id = x,
                        date = y["finish"].as_str().unwrap_or("-").to_string())));
                } else if y["publish"]["key"].is_null() {
                    d.push(Diagnostic::warning("HIT-M027", path.clone(), msg!("ref.unpublished", project = p, id = x, name = y["name"].as_str().unwrap_or(x))));
                }
                return Some(id);
            }
            let Some(y) = find(&r.old) else {
                d.push(Diagnostic::error("HIT-M022", path.clone(), msg!("ref.unknown_item", project = p, id = x)));
                return None;
            };
            d.push(Diagnostic::warning("HIT-M024", path.clone(), msg!("ref.broken_item", project = p, id = x,
                date = y["finish"].as_str().unwrap_or("-").to_string())));
            if !added.contains(&id) {
                items.push(fixed(r, &y, true)?);
            }
            Some(id)
        };
        let external = |p: &str, k: &str, d: &mut Vec<Diagnostic>, items: &mut Vec<Value>| -> Option<String> {
            let Some(r) = refs.iter().find(|r| r.project == p) else {
                // No reference (or nothing to show): its diagnostic already said so, or it still needs declaring.
                if !list(doc, "references").any(|x| x["id"] == p) {
                    d.push(Diagnostic::error("HIT-M022", path.clone(), msg!("ref.undeclared", project = p)));
                }
                return None;
            };
            let find = |v: &Value| list(v, "items").find(|x| x["publish"]["key"] == k).cloned();
            if let Some(x) = find(&r.seen) {
                // In the cache, a milestone no longer published is kept marked with `gone`.
                if x["gone"] == true {
                    d.push(Diagnostic::warning("HIT-M024", path.clone(), msg!("ref.broken", project = p, key = k,
                        date = x["finish"].as_str().unwrap_or("-").to_string())));
                }
                return Some(format!("{p}:{}", x["id"].as_str().unwrap_or("")));
            }
            // A key never seen published cannot be linked.
            let Some(x) = find(&r.old) else {
                d.push(Diagnostic::error("HIT-M022", path.clone(), msg!("ref.unknown_key", project = p, key = k)));
                return None;
            };
            // The key is no longer published: the link continues with the last known date.
            d.push(Diagnostic::warning("HIT-M024", path.clone(), msg!("ref.broken", project = p, key = k,
                date = x["finish"].as_str().unwrap_or("-").to_string())));
            let id = format!("{p}:{}", x["id"].as_str().unwrap_or(""));
            if !added.contains(&id) {
                items.push(fixed(r, &x, true)?);
            }
            Some(id)
        };
        let (from, to) = match (&ea, &eb) {
            (End::Own(_), End::Own(_)) => (a.to_string(), b.to_string()),
            (End::Key(p, k), End::Own(o)) | (End::Own(o), End::Key(p, k)) => {
                let Some(x) = external(p, k, d, &mut items) else { continue };
                if matches!(ea, End::Key(..)) { (x, o.to_string()) } else { (o.to_string(), x) }
            }
            (End::Id(p, k), End::Own(o)) | (End::Own(o), End::Id(p, k)) => {
                let Some(x) = by_id(p, k, d, &mut items) else { continue };
                if matches!(ea, End::Id(..)) { (x, o.to_string()) } else { (o.to_string(), x) }
            }
            _ => {
                d.push(Diagnostic::error("HIT-M022", path, msg!("ref.not_own", from = a, to = b)));
                continue;
            }
        };
        let mut v = l.clone();
        v["from"] = json!(from);
        v["to"] = json!(to);
        // The lag towards another plan is measured with the own item's calendar, not the continuous one.
        if eb.external() && v.get("lagCalendar").is_none() {
            let cal = list(doc, "items").find(|x| x["id"] == a).and_then(|x| x["calendar"].as_str())
                .or(doc["project"]["calendar"].as_str()).unwrap_or("standard");
            v["lagCalendar"] = json!(cal);
        }
        links.push(v);
        map.push(i);
    }
    if items.iter().any(|x| x["calendar"] == FIXED_CAL) {
        let mut cals: Vec<Value> = list(doc, "calendars").cloned().collect();
        cals.push(json!({"id": FIXED_CAL, "workdays": [1, 2, 3, 4, 5, 6, 7], "shifts": ["00:00-24:00"], "hoursPerDay": 24}));
        out["calendars"] = json!(cals);
    }
    // An item whose summary task is not shown (a broken key of a plan that no longer publishes anything) goes loose.
    let ids: BTreeSet<String> = items.iter().filter_map(|i| i["id"].as_str().map(String::from)).collect();
    for it in items.iter_mut().filter(|i| i["ref"].is_object()) {
        if it["parent"].as_str().is_some_and(|q| !ids.contains(q)) {
            it.as_object_mut().map(|o| o.shift_remove("parent"));
        }
    }
    out["items"] = json!(items);
    out["links"] = json!(links);
    (out, map, refs)
}

/// Computes a plan with references. `loaded` brings, by short reference name, the plans that
/// the host program read (`None` if it could not); those missing are taken from the cache. The result is the original
/// document with its `computed`, which includes the other plans' items in `computed.items` and their
/// description in `computed.references`.
pub fn schedule_with(doc: &Value, loaded: &BTreeMap<String, Option<Value>>, opt: Options) -> Result<(Value, Vec<Diagnostic>), Vec<Diagnostic>> {
    let mut extra = Vec::new();
    let (resolved, map, refs) = resolve(doc, loaded, &mut extra);
    let own = list(doc, "items").count();
    let back = |mut x: Diagnostic| -> Option<Diagnostic> {
        if let Some(n) = x.path.strip_prefix("/links/").and_then(|r| r.split('/').next()).and_then(|n| n.parse::<usize>().ok()) {
            let rest = &x.path["/links/".len() + n.to_string().len()..];
            x.path = format!("/links/{}{rest}", map.get(n)?);
        }
        // Items of other plans are not judged here: their owner sees their own warnings.
        if let Some(r) = x.path.strip_prefix("/items/").map(|r| r.split('/').next().unwrap_or("")) {
            let ext = r.parse::<usize>().map_or_else(|_| refs.iter().any(|f| r == f.project || r.starts_with(&format!("{}:", f.project))), |n| n >= own);
            // Errors are reported: without them it would not be clear why it does not compute.
            if ext && !x.is_error() {
                return None;
            }
        }
        Some(x)
    };
    let (plan, diags) = parse_plan(&resolved);
    let Some(plan) = plan else {
        let mut e: Vec<Diagnostic> = diags.into_iter().filter_map(back).collect();
        e.extend(extra);
        return Err(e);
    };
    let s = schedule(plan.clone(), opt).map_err(|e| e.into_iter().filter_map(back).collect::<Vec<_>>())?;
    let mut computed = s.to_computed(&resolved);
    let mut d: Vec<Diagnostic> = diags.into_iter().chain(s.diagnostics).filter_map(back).collect();
    d.extend(extra);

    // Late deliveries: an own item arriving late to another plan's key does not move it.
    let ids: Vec<&str> = list(&resolved, "items").filter_map(|i| i["id"].as_str()).collect();
    for (k, l) in plan.links.iter().enumerate() {
        let Some(r) = refs.iter().find(|r| l.to.starts_with(&format!("{}:", r.project))) else { continue };
        if l.info || !ids.contains(&l.from.as_str()) {
            continue;
        }
        let at = |id: &str, f: &str| instant(&computed["items"][id][f]);
        let (pa, sa) = match l.kind {
            LinkType::FS => (at(&l.from, "finish"), at(&l.to, "start")),
            LinkType::SS => (at(&l.from, "start"), at(&l.to, "start")),
            LinkType::FF => (at(&l.from, "finish"), at(&l.to, "finish")),
            LinkType::SF => (at(&l.from, "start"), at(&l.to, "finish")),
        };
        let (Some(pa), Some(sa)) = (pa, sa) else { continue };
        let it = plan.items.iter().find(|i| i.id == l.from);
        let cal = &plan.calendars[it.map_or(&plan.calendar, |i| &i.calendar)];
        let lc = l.lag_calendar.as_ref().map_or(cal, |c| &plan.calendars[c]);
        let lag = match l.lag {
            crate::model::Lag::Minutes(m) => m,
            crate::model::Lag::Percent(p) => it.map_or(0, |i| i.duration * p / 100),
        };
        let need = if lag >= 0 { lc.add_work(pa, lag) } else { lc.sub_work(pa, -lag) };
        let late = cal.work_between(sa, need);
        if late > 0 {
            let days = format!("{}", (late as f64 / cal.minutes_per_day.max(1) as f64 * 10.0).round() / 10.0);
            let key = list(&resolved, "items").find(|i| i["id"] == l.to.as_str()).and_then(|i| i["ref"]["key"].as_str().or(i["name"].as_str()).or(i["ref"]["id"].as_str())).unwrap_or("").to_string();
            d.push(Diagnostic::warning("HIT-M023", format!("/links/{}", map.get(k).copied().unwrap_or(k)),
                msg!("ref.late", id = &l.from, days = days, project = &r.project, key = key)));
        }
    }

    // What the viewer needs to show the other plans, without touching the user's document.
    let mut described = Vec::new();
    for r in &refs {
        let items: Vec<Value> = list(&resolved, "items").filter(|i| i["ref"]["plan"] == r.project.as_str()).cloned().collect();
        let global = list(doc, "references").find(|x| x["id"] == r.project.as_str()).map_or(Value::Null, |x| x["project"].clone());
        let mut x = json!({"id": r.project, "project": global, "name": r.seen["name"].as_str().unwrap_or(&r.project), "items": items});
        // Freshly read, the time is that of the last saved cache (the core has no clock).
        if let Some(t) = r.seen["readAt"].as_str().or(r.old["readAt"].as_str()) {
            x["readAt"] = json!(t);
        }
        if r.stale {
            x["stale"] = json!(true);
        }
        described.push(x);
    }
    computed["references"] = json!(described);
    computed["inputHash"] = json!(crate::input_hash(doc));
    let mut out = doc.clone();
    out.as_object_mut().unwrap().insert("computed".into(), computed);
    Ok((out, d))
}

/// The new cache of each reference whose plan was read successfully: `(position in references, cache)`.
/// `read_at` is set by whoever read the files (the core has no clock).
pub fn refreshed(doc: &Value, loaded: &BTreeMap<String, Option<Value>>, read_at: &str) -> Vec<(usize, Value)> {
    let mut out = Vec::new();
    for (i, r) in list(doc, "references").enumerate() {
        let Some(p) = r["id"].as_str() else { continue };
        let Some(Some(x)) = loaded.get(p) else { continue };
        if x["project"]["id"] != r["project"] {
            continue;
        }
        if let Ok(mut v) = view(x) {
            v["readAt"] = json!(read_at);
            // What this plan links and the other stopped publishing or showing is kept with its last
            // date, marked: the link is broken, not invalid (§5.5).
            let ends: Vec<&str> = list(doc, "links").flat_map(|l| [l["from"].as_str(), l["to"].as_str()]).flatten().collect();
            let keys: BTreeSet<&str> = ends.iter().filter_map(|e| e.split_once('#').filter(|(q, _)| *q == p).map(|x| x.1)).collect();
            let ids: BTreeSet<&str> = ends.iter().filter(|e| !e.contains('#')).filter_map(|e| e.split_once(':').filter(|(q, _)| *q == p).map(|x| x.1)).collect();
            let mut gone: Vec<Value> = list(&r["cache"], "items")
                .filter(|o| {
                    let by_key = o["publish"]["key"].as_str().is_some_and(|k| keys.contains(k) && !list(&v, "items").any(|n| n["publish"]["key"] == k));
                    let by_id = o["id"].as_str().is_some_and(|i| ids.contains(i) && !list(&v, "items").any(|n| n["id"] == i));
                    by_key || by_id
                })
                .cloned()
                .collect();
            for g in &mut gone {
                g["gone"] = json!(true);
                if let Some(o) = g.as_object_mut() {
                    o.shift_remove("parent");
                }
            }
            if let Some(items) = v["items"].as_array_mut() {
                items.extend(gone);
            }
            out.push((i, v));
        }
    }
    out
}

/// The document ready to compute with `parse_plan`: with the items of other plans (from their
/// cache) if it has references, or the same document if not. For whoever needs the `Schedule`.
pub fn calculable(doc: &Value) -> Cow<'_, Value> {
    if !uses_references(doc) {
        return Cow::Borrowed(doc);
    }
    let mut d = Vec::new();
    Cow::Owned(resolve(doc, &BTreeMap::new(), &mut d).0)
}

/// Only the own plan: without references or links to other plans. For exporting to formats that
/// do not know them (Microsoft Project, Excel).
pub fn own_only(doc: &Value) -> Cow<'_, Value> {
    if !uses_references(doc) {
        return Cow::Borrowed(doc);
    }
    let mut out = doc.clone();
    if let Some(o) = out.as_object_mut() {
        o.shift_remove("references");
    }
    if let Some(l) = out["links"].as_array_mut() {
        l.retain(|l| [&l["from"], &l["to"]].iter().all(|e| !e.as_str().is_some_and(|s| s.contains('#'))));
    }
    Cow::Owned(out)
}

/// Is `id` an item of another plan in the computable document?
pub fn is_external(doc: &Value, id: &str) -> bool {
    list(doc, "references").any(|r| r["id"].as_str().is_some_and(|p| id == p || id.strip_prefix(p).is_some_and(|x| x.starts_with(':'))))
}

/// Links of this plan in which an own item is predecessor of one from another plan: those that
/// ask the other owner for their item to follow ours (link requests, §5.5). Each with
/// `ref` (short name), `project`, `source`, `from` (own id), `key` (its published key, if it
/// has one), `item` (id of the foreign item, if known), `type` and `lag`.
pub fn outgoing(doc: &Value) -> Vec<Value> {
    let names: BTreeSet<&str> = list(doc, "references").filter_map(|r| r["id"].as_str()).collect();
    let mut out = vec![];
    for l in list(doc, "links") {
        let (a, b) = (l["from"].as_str().unwrap_or(""), l["to"].as_str().unwrap_or(""));
        let (End::Own(own), target) = (end(a, &names), end(b, &names)) else { continue };
        let (p, item) = match target {
            End::Id(p, x) => (p, Some(x.to_string())),
            End::Key(p, k) => {
                let r = list(doc, "references").find(|r| r["id"] == p);
                let x = r.and_then(|r| list(&r["cache"], "items").find(|i| i["publish"]["key"] == k)).and_then(|i| i["id"].as_str()).map(String::from);
                (p, x)
            }
            _ => continue,
        };
        let Some(r) = list(doc, "references").find(|r| r["id"] == p) else { continue };
        let me = list(doc, "items").find(|i| i["id"] == own);
        out.push(json!({"ref": p, "project": r["project"], "source": r["source"], "from": own,
            "fromName": me.and_then(|i| i["name"].as_str()).unwrap_or(own),
            "key": me.map_or(Value::Null, |i| i["publish"]["key"].clone()),
            "item": item, "type": l["type"].as_str().unwrap_or("FS"), "lag": l["lag"].clone()}));
    }
    out
}

/// Would the link `pred` (from plan `other`) → `succ` (from `doc`) close a cycle between two plans?
/// The relations of both plans are joined, including those each has with the other, without
/// looking at more plans. Returns the cycle chain, with each plan's ids as they are (§5.5, `HIT-M028`).
pub fn cross_cycle(doc: &Value, other: &Value, pred: &str, succ: &str) -> Option<Vec<String>> {
    // Nodes: "a:<id>" for `doc`, "b:<id>" for `other`.
    let side = |d: &Value, me: &str, them_id: &Value, them: &str| -> Vec<(String, String)> {
        let refs: Vec<(&str, &Value)> = list(d, "references").filter_map(|r| Some((r["id"].as_str()?, r))).collect();
        let names: BTreeSet<&str> = refs.iter().map(|x| x.0).collect();
        let node = |e: End| -> Option<String> {
            match e {
                End::Own(x) => Some(format!("{me}:{x}")),
                End::Id(p, x) => refs.iter().find(|r| r.0 == p && r.1["project"] == *them_id).map(|_| format!("{them}:{x}")),
                End::Key(p, k) => refs.iter().find(|r| r.0 == p && r.1["project"] == *them_id)
                    .and_then(|r| list(&r.1["cache"], "items").find(|i| i["publish"]["key"] == k)?["id"].as_str().map(|x| format!("{them}:{x}"))),
                End::Bad => None,
            }
        };
        list(d, "links")
            .filter(|l| l["strength"] != "info")
            .filter_map(|l| Some((node(end(l["from"].as_str()?, &names))?, node(end(l["to"].as_str()?, &names))?)))
            .collect()
    };
    let mut edges = side(doc, "a", &other["project"]["id"], "b");
    edges.extend(side(other, "b", &doc["project"]["id"], "a"));
    edges.push((format!("b:{pred}"), format!("a:{succ}")));
    let mut next: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (x, y) in &edges {
        next.entry(x.as_str()).or_default().push(y.as_str());
    }
    // Do we get back from `succ` to `pred`? Breadth-first walk recording where each node was reached from.
    let (start, goal) = (format!("a:{succ}"), format!("b:{pred}"));
    let mut from: BTreeMap<&str, &str> = BTreeMap::new();
    let mut queue = std::collections::VecDeque::from([start.as_str()]);
    let mut seen = BTreeSet::from([start.as_str()]);
    while let Some(n) = queue.pop_front() {
        if n == goal {
            let mut chain = vec![n.to_string()];
            let mut c = n;
            while let Some(p) = from.get(c) {
                chain.push(p.to_string());
                c = p;
            }
            chain.reverse();
            chain.push(start.clone());
            return Some(chain);
        }
        for m in next.get(n).into_iter().flatten() {
            if seen.insert(m) {
                from.insert(m, n);
                queue.push_back(m);
            }
        }
    }
    None
}
