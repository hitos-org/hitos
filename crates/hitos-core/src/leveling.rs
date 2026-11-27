// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Resource leveling (§7.13): computes the `levelingDelay` values that remove overallocations of
//! work resources, like MS Project's "Level All". It is an editing convenience: it returns a
//! transaction; date calculation only adds the delays that remain written in the plan.
//!
//! Method (deterministic): start from zero delays and repeat: compute; take the first
//! overallocated day (the earliest; tie, the resource with the lowest id); of that resource's tasks that
//! work that day, delay the one with the latest start (tie: more total slack, then the lowest
//! row) until the first of the others finishes, and at least until the next day. The delay is
//! elapsed time, as in MS Project. Started tasks, tasks with MSO or MFO,
//! and tasks from other plans are not delayed; a day that cannot be resolved this way is left and reported.

use crate::edit::minutes_iso;
use crate::i18n::Msg;
use crate::model::{outline_order, parse_plan, ConstraintType, Item, Kind};
use crate::resources::day_text;
use crate::schedule::{schedule, Options};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const MIN_PER_DAY: i64 = 1440;

/// Leveling result: the transaction, the tasks left delayed and the days that remain
/// overallocated (resource, day `YYYY-MM-DD`).
#[derive(Debug, Default)]
pub struct Leveled {
    pub ops: Vec<Value>,
    pub delayed: Vec<String>,
    pub unresolved: Vec<(String, String)>,
}

fn first_error(d: Vec<crate::model::Diagnostic>) -> Msg {
    d.into_iter().find(|x| x.severity == "error").map(|x| x.msg).unwrap_or_else(|| crate::msg!("edit.no_items"))
}

/// Levels the whole plan. Previous delays are redone from zero.
pub fn level(doc: &Value) -> Result<Leveled, Msg> {
    let calc = crate::reference::calculable(doc);
    let (plan, d) = parse_plan(&calc);
    let mut plan = plan.ok_or_else(|| first_error(d))?;
    for it in plan.items.iter_mut() {
        it.leveling_delay = 0;
    }
    let row: BTreeMap<String, usize> = outline_order(doc).into_iter().enumerate().map(|(k, id)| (id.to_string(), k)).collect();
    let mut skip: BTreeSet<(String, i64)> = BTreeSet::new();
    let limit = 50 + 20 * plan.items.len();
    for _ in 0..limit {
        let s = schedule(plan.clone(), Options::default()).map_err(first_error)?;
        let found = s.loads.iter().flat_map(|(r, l)| l.over_days.iter().map(move |d| (*d, r.clone()))).filter(|(d, r)| !skip.contains(&(r.clone(), *d))).min();
        let Some((day, res)) = found else { break };
        let (lo, hi) = (day * MIN_PER_DAY, (day + 1) * MIN_PER_DAY);
        let idx: BTreeMap<&str, (usize, &Item)> = plan.items.iter().enumerate().map(|(k, i)| (i.id.as_str(), (k, i))).collect();
        let mut seen = BTreeSet::new();
        let active: Vec<(usize, &Item, i64, i64, i64)> = plan
            .assignments
            .iter()
            .filter(|a| a.resource == res && seen.insert(a.task.clone()))
            .filter_map(|a| idx.get(a.task.as_str()).copied())
            .filter(|(_, it)| it.kind != Kind::Summary)
            .filter_map(|(k, it)| {
                let n = s.nodes.get(&it.id)?;
                let cal = &plan.calendars[&it.calendar];
                (cal.work_between(n.es.max(lo), n.ef.min(hi)) > 0).then_some((k, it, n.es, n.ef, n.total))
            })
            .collect();
        let movable = |it: &Item| it.actual_start.is_none() && !it.external && !matches!(it.constraint, ConstraintType::Mso | ConstraintType::Mfo);
        let victim = active.iter().filter(|x| movable(x.1)).max_by_key(|x| (x.2, x.4, row.get(&x.1.id).copied().unwrap_or(usize::MAX)));
        let Some(&(k, _, es, _, _)) = victim else {
            skip.insert((res, day));
            continue;
        };
        let Some(first_end) = active.iter().filter(|x| x.0 != k).map(|x| x.3).min() else {
            skip.insert((res, day));
            continue;
        };
        // The new delay goes from the start it would have without delay to the next working instant: so
        // it stays in whole days when both tasks start at the same time.
        let from = s.nodes[&plan.items[k].id].undelayed.unwrap_or(es);
        let delay = plan.calendars[&plan.items[k].calendar].next_work(first_end.max(hi)) - from;
        if delay <= plan.items[k].leveling_delay {
            skip.insert((res, day));
            continue;
        }
        plan.items[k].leveling_delay = delay;
    }
    // What remains overallocated after the last computation.
    let s = schedule(plan.clone(), Options::default()).map_err(first_error)?;
    let mut out = Leveled::default();
    for (r, l) in &s.loads {
        out.unresolved.extend(l.over_days.iter().map(|d| (r.clone(), day_text(*d))));
    }
    for it in plan.items.iter().filter(|i| !i.external) {
        let old = doc["items"].as_array().into_iter().flatten().find(|x| x["id"] == it.id.as_str()).and_then(|x| x.get("levelingDelay"));
        let path = format!("/items/{}/levelingDelay", it.id.replace('~', "~0").replace('/', "~1"));
        if it.leveling_delay > 0 {
            out.delayed.push(it.id.clone());
            let v = minutes_iso(it.leveling_delay, MIN_PER_DAY);
            if old.and_then(Value::as_str) != Some(v.as_str()) {
                out.ops.push(json!({"op": "replace", "path": path, "value": v}));
            }
        } else if old.is_some() {
            out.ops.push(json!({"op": "remove", "path": path}));
        }
    }
    out.delayed.sort_by_key(|id| row.get(id).copied().unwrap_or(usize::MAX));
    Ok(out)
}

/// Clear leveling: removes all `levelingDelay` values.
pub fn clear(doc: &Value) -> Vec<Value> {
    doc["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|x| x.get("levelingDelay").is_some())
        .filter_map(|x| x["id"].as_str())
        .map(|id| json!({"op": "remove", "path": format!("/items/{}/levelingDelay", id.replace('~', "~0").replace('/', "~1"))}))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Standard calendar (08-12 and 13-17). Ana at 100 % on A (3 d) and B (2 d), no relations: Mon 4 has 200 %.
    fn plan() -> Value {
        json!({"hitos": "0.1", "project": {"start": "2027-01-04"},
            "resources": [{"id": "ana", "name": "Ana"}],
            "items": [{"id": "A", "type": "task", "duration": "P3D"}, {"id": "B", "type": "task", "duration": "P2D"}],
            "links": [], "assignments": [{"task": "A", "resource": "ana"}, {"task": "B", "resource": "ana"}]})
    }

    fn calc(d: &Value, ops: &[Value]) -> Value {
        crate::schedule_document(&crate::ops::apply(d, ops).unwrap(), Options::default()).unwrap().0["computed"].clone()
    }

    #[test]
    fn retrasa_la_de_mas_holgura_hasta_que_termina_la_otra() {
        // Same start; B has 1 d of slack and A none: B waits for A to finish (Wed 6 17:00):
        // delay of 3 d, starts Thu 7 and finishes Fri 8.
        let r = level(&plan()).unwrap();
        assert_eq!(r.ops, vec![json!({"op": "replace", "path": "/items/B/levelingDelay", "value": "P3D"})]);
        assert_eq!((r.delayed.clone(), r.unresolved.len()), (vec!["B".to_string()], 0));
        let c = calc(&plan(), &r.ops);
        assert_eq!((c["items"]["B"]["start"].clone(), c["items"]["B"]["finish"].clone()), (json!("2027-01-07T08:00"), json!("2027-01-08T17:00")));
        assert!(c["resources"]["ana"]["overallocatedDays"] == 0);
        // Leveling again changes nothing; clearing removes the delay.
        let d = crate::ops::apply(&plan(), &r.ops).unwrap();
        assert!(level(&d).unwrap().ops.is_empty());
        assert_eq!(clear(&d), vec![json!({"op": "remove", "path": "/items/B/levelingDelay"})]);
    }

    #[test]
    fn no_mueve_lo_empezado_ni_lo_fijo() {
        // B already started: A is delayed, even though it has less slack (A waits for B's finish, Tue 5 17:00: 2 d).
        let mut d = plan();
        d["items"][1]["actualStart"] = json!("2027-01-04");
        let r = level(&d).unwrap();
        assert_eq!(r.ops, vec![json!({"op": "replace", "path": "/items/A/levelingDelay", "value": "P2D"})]);
        // Both with MSO: not possible; the two days they overlap (Mon 4 and Tue 5) remain unresolved.
        let mut d = plan();
        for k in 0..2 {
            d["items"][k]["constraint"] = json!({"type": "MSO", "date": "2027-01-04"});
        }
        let r = level(&d).unwrap();
        assert!(r.ops.is_empty());
        assert_eq!(r.unresolved, vec![("ana".to_string(), "2027-01-04".to_string()), ("ana".to_string(), "2027-01-05".to_string())]);
    }

    #[test]
    fn rehace_desde_cero() {
        // An old delay that is no longer needed (B without Ana) is removed.
        let mut d = plan();
        d["assignments"] = json!([{"task": "A", "resource": "ana"}]);
        d["items"][1]["levelingDelay"] = json!("P1D");
        assert_eq!(level(&d).unwrap().ops, vec![json!({"op": "remove", "path": "/items/B/levelingDelay"})]);
    }
}
