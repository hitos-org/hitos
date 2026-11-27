// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Event catalog and its detection by comparing two plan states.
//! It is a pure function: there is no clock. A delay caused by the passage of time appears when `statusDate` advances.

use crate::calendar::format_instant;
use crate::hash::input_hash;
use crate::model::{parse_plan, Diagnostic, Kind};
use crate::schedule::{schedule, Options, Schedule};

use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Event types allowed in `triggers[].on.event`.
pub const EVENT_TYPES: [&str; 10] = [
    "hitos.project.finish_changed",
    "hitos.project.status_date_changed",
    "hitos.item.start_changed",
    "hitos.item.finish_changed",
    "hitos.item.critical_changed",
    "hitos.item.deadline_at_risk",
    "hitos.item.deadline_recovered",
    "hitos.item.started",
    "hitos.item.completed",
    "hitos.item.start_overdue",
];

/// Scheduled plan with all its diagnostics (from reading and from scheduling), for comparing states.
pub fn scheduled(doc: &Value) -> Result<(Schedule, Vec<Diagnostic>), Vec<Diagnostic>> {
    let (plan, mut d) = parse_plan(&crate::reference::calculable(doc));
    let Some(plan) = plan else { return Err(d) };
    let s = schedule(plan, Options::default())?;
    d.extend(s.diagnostics.iter().cloned());
    Ok((s, d))
}

fn completed(i: &crate::model::Item) -> bool {
    i.actual_finish.is_some() || (i.actual_start.is_some() && i.percent == 100)
}

/// Event in CloudEvents 1.0 format. The id is the content hash, so repeating detection does not duplicate events.
fn envelope(kind: &str, project: &str, subject: Option<&str>, data: Value) -> Value {
    let mut e = json!({"specversion": "1.0", "type": kind, "source": format!("hitos:project/{project}"),
        "datacontenttype": "application/json", "data": data});
    if let Some(s) = subject {
        e["subject"] = json!(s);
    }
    let h = input_hash(&e);
    let hex = &h["sha256:".len()..];
    e["id"] = json!(&hex[..32]);
    e
}

/// Events produced by going from `before` to `after`, as a single batch and in deterministic order.
pub fn detect(before: &Value, after: &Value) -> Result<Vec<Value>, Vec<Diagnostic>> {
    let (a, b) = (scheduled(before)?.0, scheduled(after)?.0);
    Ok(detect_scheduled(before, &a, after, &b))
}

fn days(cal: &crate::calendar::Calendar, x: i64, y: i64) -> f64 {
    cal.work_between(x, y) as f64 / cal.minutes_per_day.max(1) as f64
}

/// Only the project finish event (`hitos.project.finish_changed`), if it changed.
pub fn finish_event(after: &Value, a: &Schedule, b: &Schedule) -> Option<Value> {
    let project = after["project"]["id"].as_str().unwrap_or("");
    let pcal = &b.plan.calendars[&b.plan.calendar];
    (a.finish != b.finish).then(|| {
        envelope("hitos.project.finish_changed", project, None, json!({
            "before": format_instant(a.finish), "after": format_instant(b.finish), "deltaDays": days(pcal, a.finish, b.finish)}))
    })
}

/// `detect` with both states already scheduled (`scheduled`): callers that already have them do not recompute.
pub fn detect_scheduled(before: &Value, a: &Schedule, after: &Value, b: &Schedule) -> Vec<Value> {
    let project = after["project"]["id"].as_str().unwrap_or("");
    let pcal = &b.plan.calendars[&b.plan.calendar];
    let mut out: Vec<Value> = finish_event(after, a, b).into_iter().collect();
    // Passage of time: the status date advances (or is set or removed). Shown as written.
    if a.plan.status_date != b.plan.status_date {
        let written = |d: &Value| d["project"]["statusDate"].as_str().map(String::from);
        let delta = match (a.plan.status_date, b.plan.status_date) {
            (Some(x), Some(y)) => json!(days(pcal, x, y)),
            _ => Value::Null,
        };
        out.push(envelope("hitos.project.status_date_changed", project, None, json!({
            "before": written(before), "after": written(after), "deltaDays": delta})));
    }
    let crit_a: BTreeSet<&String> = a.critical.iter().collect();
    let crit_b: BTreeSet<&String> = b.critical.iter().collect();
    // Indexes by id: with thousands of items, searching the list for each one would be quadratic.
    let docs: BTreeMap<&str, &Value> = after["items"].as_array().into_iter().flatten().filter_map(|d| Some((d["id"].as_str()?, d))).collect();
    let olds: BTreeMap<&str, &crate::model::Item> = a.plan.items.iter().map(|i| (i.id.as_str(), i)).collect();
    for it in &b.plan.items {
        let Some(&old) = olds.get(it.id.as_str()) else { continue };
        let (Some((s0, f0)), Some((s1, f1))) = (a.dates(&it.id), b.dates(&it.id)) else { continue };
        let src = docs.get(it.id.as_str()).copied().unwrap_or(&Value::Null);
        let mut item = json!({"id": it.id, "type": src["type"]});
        for k in ["name", "class", "parent"] {
            if !src[k].is_null() {
                item[k] = src[k].clone();
            }
        }
        let cal = &b.plan.calendars[&it.calendar];
        let mut push = |kind: &str, mut data: Value| {
            data["item"] = item.clone();
            out.push(envelope(kind, project, Some(&it.id), data));
        };
        if s0 != s1 {
            push("hitos.item.start_changed", json!({"before": format_instant(s0), "after": format_instant(s1), "deltaDays": days(cal, s0, s1)}));
        }
        if f0 != f1 {
            push("hitos.item.finish_changed", json!({"before": format_instant(f0), "after": format_instant(f1), "deltaDays": days(cal, f0, f1)}));
        }
        if it.kind == Kind::Summary {
            continue;
        }
        // Finishing a task takes it off the critical path; that change is already counted by `completed`.
        if crit_a.contains(&it.id) != crit_b.contains(&it.id) && !completed(it) {
            push("hitos.item.critical_changed", json!({"critical": crit_b.contains(&it.id)}));
        }
        let risk_a = old.deadline.is_some_and(|d| f0 > d);
        let risk_b = it.deadline.is_some_and(|d| f1 > d);
        if risk_a != risk_b {
            let d = it.deadline.or(old.deadline).unwrap();
            let kind = if risk_b { "hitos.item.deadline_at_risk" } else { "hitos.item.deadline_recovered" };
            // The deadline is shown as written: `2013-11-29` is the end of that day.
            let written = src["deadline"].as_str().map_or_else(|| format_instant(d), String::from);
            push(kind, json!({"deadline": written, "finish": format_instant(f1), "deltaDays": days(cal, d, f1)}));
        }
        if old.actual_start.is_none() && it.actual_start.is_some() {
            push("hitos.item.started", json!({"actualStart": format_instant(it.actual_start.unwrap())}));
        }
        if !completed(old) && completed(it) {
            push("hitos.item.completed", json!({"finish": format_instant(f1)}));
        }
        // It was due to start, per the previous state, before the new status date and has still not started.
        if let Some(st) = b.plan.status_date {
            let was_due = a.plan.status_date.is_some_and(|x| s0 < x);
            if it.actual_start.is_none() && it.duration > 0 && s0 < st && !was_due {
                push("hitos.item.start_overdue", json!({"plannedStart": format_instant(s0), "statusDate": format_instant(st)}));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_id_es_estable_y_depende_del_contenido() {
        let a = envelope("hitos.item.started", "p", Some("A"), json!({"x": 1}));
        let b = envelope("hitos.item.started", "p", Some("A"), json!({"x": 1}));
        let c = envelope("hitos.item.started", "p", Some("A"), json!({"x": 2}));
        assert_eq!(a["id"], b["id"]);
        assert_ne!(a["id"], c["id"]);
        assert_eq!(a["id"].as_str().unwrap().len(), 32);
    }
}
