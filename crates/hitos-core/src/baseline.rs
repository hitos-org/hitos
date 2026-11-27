// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Freezing a baseline: copies the scheduled dates and costs to `baselines` as plan input.

use crate::calendar::format_instant;
use crate::model::{parse_plan, Diagnostic, Kind};
use crate::resources::money;
use crate::schedule::{schedule, Options};
use serde_json::{json, Map, Value};

/// Returns the document with baseline `id` (re)written. If the plan had no active one, this one becomes active.
/// With `only`, only those items are (re)written and the rest of the baseline is kept:
/// useful for tasks added after it was frozen.
pub fn capture(doc: &Value, id: &str, name: Option<&str>, only: Option<&[String]>) -> Result<Value, Vec<Diagnostic>> {
    let (plan, d) = parse_plan(&crate::reference::calculable(doc));
    let s = schedule(plan.ok_or(d)?, Options::default())?;
    let previous = doc["baselines"].as_array().into_iter().flatten().find(|b| b["id"] == id).cloned();
    if let Some(list) = only {
        if let Some(bad) = list.iter().find(|x| !s.plan.items.iter().any(|i| &i.id == *x)) {
            return Err(vec![Diagnostic::error("HIT-R003", "/items", crate::msg!("diag.missing_item", id = bad))]);
        }
    }
    let mut items: Map<String, Value> = match (&previous, only) {
        (Some(p), Some(_)) => p["items"].as_object().cloned().unwrap_or_default(),
        _ => Map::new(),
    };
    let src: Vec<&Value> = doc["items"].as_array().into_iter().flatten().collect();
    for it in &s.plan.items {
        if only.is_some_and(|l| !l.contains(&it.id)) || crate::reference::is_external(doc, &it.id) {
            continue;
        }
        let Some((a, b)) = s.dates(&it.id) else { continue };
        let mut e = json!({"start": format_instant(a), "finish": format_instant(b)});
        if it.kind == Kind::Task {
            if let Some(dur) = src.iter().find(|x| x["id"] == it.id.as_str()).and_then(|x| x.get("duration")) {
                e["duration"] = dur.clone();
            }
        }
        if let Some(c) = s.costs.get(&it.id) {
            e["cost"] = money(c.cost);
            if let Some((own, _, _)) = c.own {
                e["ownCost"] = money(own);
            }
            if c.work > 0 {
                e["workHours"] = json!(c.work as f64 / 60.0);
            }
        }
        items.insert(it.id.clone(), e);
    }
    let previous_name = previous.as_ref().and_then(|p| p.get("name")).cloned();
    let mut bl = previous.filter(|_| only.is_some()).unwrap_or_else(|| json!({"id": id}));
    bl["items"] = Value::Object(items);
    match (name, previous_name) {
        (Some(n), _) => bl["name"] = json!(n),
        (None, Some(n)) => bl["name"] = n,
        _ => {}
    }
    if let Some(sd) = s.plan.status_date {
        bl["statusDate"] = json!(format_instant(sd));
    }
    let mut out = doc.clone();
    let o = out.as_object_mut().unwrap();
    let list = o.entry("baselines").or_insert_with(|| json!([]));
    let arr = list.as_array_mut().ok_or_else(Vec::new)?;
    match arr.iter_mut().find(|b| b["id"] == id) {
        Some(b) => *b = bl,
        None => arr.push(bl),
    }
    if out["project"].get("baseline").is_none() {
        out["project"]["baseline"] = json!(id);
    }
    Ok(out)
}

/// Finish differences between two baselines, in calendar days, for the items present in both.
pub fn compare(doc: &Value, a: &str, b: &str) -> Result<Vec<(String, String, String)>, crate::i18n::Msg> {
    let find = |id: &str| doc["baselines"].as_array().into_iter().flatten().find(|x| x["id"] == id).cloned().ok_or_else(|| crate::msg!("diag.missing_baseline", id = id));
    let (x, y) = (find(a)?, find(b)?);
    let mut out = vec![];
    for (k, v) in x["items"].as_object().into_iter().flatten() {
        let (fa, fb) = (v["finish"].as_str().unwrap_or(""), y["items"][k]["finish"].as_str().unwrap_or(""));
        if !fb.is_empty() && fa != fb {
            out.push((k.clone(), fa.to_string(), fb.to_string()));
        }
    }
    Ok(out)
}
