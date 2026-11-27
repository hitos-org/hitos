// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Costs (§7.9): what each item costs, what has been spent and what remains, and when that money
//! falls in time (cost by period, §7.9.1). Amounts in cents, work in minutes.

use crate::calendar::{format_instant, Calendar, MIN_PER_DAY};
use crate::model::{Diagnostic, Item, Kind, Plan};
use crate::resources::{day_text, loads, money, rate_at, work_days, Accrue, Assignment, Load, Resource, ResourceType};
use crate::schedule::{done_pct, summary_pct, NodeResult, Schedule};
use crate::usage::{periods, Step};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// Cost and work of an item (cents and minutes). The key "" is the project.
#[derive(Clone, Debug, Default)]
pub struct ItemCost {
    /// Actual plus remaining.
    pub cost: i64,
    pub actual: i64,
    pub remaining: i64,
    pub work: i64,
    pub assignments: Vec<AssignmentCost>,
    /// Summary task with its own assignments (§7.9): its cost, its actual cost and the summary's progress (0-100).
    pub own: Option<(i64, i64, i64)>,
    /// Where the money of this item goes (its assignments and its fixed cost), only on leaves and on summary
    /// tasks with their own assignments: their actual and remaining amounts add up to `actual` and `remaining`.
    pub parts: Vec<Part>,
    /// Start, resume point (what is done lies before it) and finish of the item's work.
    pub span: Option<(i64, i64, i64)>,
    pub calendar: String,
}

#[derive(Clone, Debug)]
pub struct AssignmentCost {
    pub resource: String,
    pub work: i64,
    pub cost: i64,
    pub actual: i64,
    /// Work actually done, when recorded (`actualWork`).
    pub actual_work: Option<i64>,
}

/// A share of an item's cost: one assignment (`resource`) or the fixed cost (`None`).
#[derive(Clone, Debug)]
pub struct Part {
    pub resource: Option<String>,
    pub actual: i64,
    pub remaining: i64,
    pub accrue: Accrue,
}

/// `a × b / c` rounded to the nearest, halves up (non-negative values).
fn share(a: i64, b: i64, c: i64) -> i64 {
    if c == 0 {
        return 0;
    }
    ((2 * a as i128 * b as i128 + c as i128).div_euclid(2 * c as i128)) as i64
}

/// Splits `total` in proportion to `weights` so that the parts add up exactly (cumulative rounding).
/// Without weight, everything goes to the last part.
fn split(total: i64, weights: &[i64]) -> Vec<i64> {
    let sum: i64 = weights.iter().sum();
    let mut out = vec![0; weights.len()];
    if sum == 0 {
        if let Some(l) = out.last_mut() {
            *l = total;
        }
        return out;
    }
    let (mut acc, mut prev) = (0, 0);
    for (o, w) in out.iter_mut().zip(weights) {
        acc += w;
        let c = share(total, acc, sum);
        *o = c - prev;
        prev = c;
    }
    out
}

/// Cents of `work` minutes of a work resource spread over `[a, b)` of `cal`: each stretch of the span pays the
/// hourly rate in effect then (§7.9). Without working time in the span, the rate at `a`.
pub(crate) fn hourly(r: &Resource, work: i64, a: i64, b: i64, cal: &Calendar) -> i64 {
    let total = if b > a { cal.work_between(a, b) } else { 0 };
    let mut cuts: Vec<i64> = r.rates.iter().map(|x| x.from).filter(|f| *f > a && *f < b).collect();
    if total == 0 || cuts.is_empty() {
        return (work * rate_at(r, a).map_or(0, |x| x.hour) + 30) / 60;
    }
    cuts.push(b);
    let (mut num, mut from, mut cum, mut done) = (0i64, a, 0, 0);
    for t in cuts {
        cum += cal.work_between(from, t);
        let w = share(work, cum, total);
        num += (w - done) * rate_at(r, from).map_or(0, |x| x.hour);
        done = w;
        from = t;
    }
    (num + 30) / 60
}

/// Cents of `work` minutes of which `ot` are overtime: regular hours over the span, overtime at the
/// overtime rate in effect at `a`.
fn work_cost(r: &Resource, work: i64, ot: i64, a: i64, b: i64, cal: &Calendar) -> i64 {
    let ot = ot.min(work);
    hourly(r, work - ot, a, b, cal) + (ot * rate_at(r, a).map_or(0, |x| x.overtime) + 30) / 60
}

/// One assignment of an item: estimate, planned work and, with `actualWork`, its actual and remaining cost.
struct Comp {
    resource: Option<String>,
    estimate: i64,
    work: i64,
    /// (actual, remaining, actual work) when the work actually done is recorded.
    recorded: Option<(i64, i64, i64)>,
    accrue: Accrue,
}

/// The assignment of `r` working `dur` minutes over `[s, f)`, with progress `p` resumed at `resume`.
#[allow(clippy::too_many_arguments)]
fn comp(a: &Assignment, r: &Resource, dur: i64, s: i64, resume: i64, f: i64, p: i64, started: bool, cal: &Calendar) -> Comp {
    let rate = rate_at(r, s);
    let per_use = rate.map_or(0, |x| x.per_use);
    let mut c = Comp { resource: Some(r.id.clone()), estimate: 0, work: 0, recorded: None, accrue: r.accrue };
    match r.rtype {
        ResourceType::Work => {
            let w = dur * a.units / 1000;
            c.work = w;
            c.estimate = work_cost(r, w, a.overtime, s, f, cal) + per_use;
            if let Some(aw) = a.actual_work {
                // Remaining work is the planned work not yet done; overtime is spread evenly over the work.
                let rw = w - share(w, p, 100);
                let ot = a.overtime.min(w);
                let (ot_a, ot_r) = if w > 0 { (share(ot, aw, w).min(aw), share(ot, rw, w)) } else { (0, 0) };
                let spent = started || aw > 0;
                let actual = work_cost(r, aw, ot_a, s, resume, cal) + if spent { per_use } else { 0 };
                let remaining = work_cost(r, rw, ot_r, resume, f, cal) + if spent { 0 } else { per_use };
                c.work = aw + rw;
                c.recorded = Some((actual, remaining, aw));
            }
        }
        ResourceType::Material => c.estimate = (a.quantity * rate.map_or(0, |x| x.per_unit) + 500) / 1000 + per_use,
        ResourceType::Cost => c.estimate = a.amount,
    }
    c
}

/// Cost of an item from its assignments and fixed cost (§7.9): what is spent (declared, recorded or by
/// progress) plus what remains of the work still to do.
fn item_cost(comps: Vec<Comp>, fixed: (i64, Accrue), p: i64, declared: Option<i64>) -> ItemCost {
    let mut comps = comps;
    comps.push(Comp { resource: None, estimate: fixed.0, work: 0, recorded: None, accrue: fixed.1 });
    // Without recorded work, the progress splits the estimate: as before, on the whole of those parts.
    let plain: i64 = comps.iter().filter(|c| c.recorded.is_none()).map(|c| c.estimate).sum();
    let plain_actual = share(plain, p, 100);
    let plain_remaining = plain - plain_actual;
    let rec_actual: i64 = comps.iter().filter_map(|c| c.recorded.map(|x| x.0)).sum();
    let rec_remaining: i64 = comps.iter().filter_map(|c| c.recorded.map(|x| x.1)).sum();
    let actual = declared.unwrap_or(plain_actual + rec_actual);
    let remaining = plain_remaining + rec_remaining;
    // Shares of each part: the remaining in proportion to the estimates; the actual in proportion to
    // what each part has spent (or to the estimates, if nothing yet).
    let plain_w: Vec<i64> = comps.iter().map(|c| if c.recorded.is_some() { 0 } else { c.estimate }).collect();
    let rem = split(plain_remaining, &plain_w);
    let spent: Vec<i64> = comps.iter().map(|c| c.recorded.map_or(share(c.estimate, p, 100), |x| x.0)).collect();
    let weights = if spent.iter().sum::<i64>() > 0 { spent.clone() } else { comps.iter().map(|c| c.estimate).collect() };
    let act = split(actual, &weights);
    let mut out = ItemCost { cost: actual + remaining, actual, remaining, ..Default::default() };
    // Each assignment shows its share, so the resources add up to the item (a declared overrun included).
    for (i, c) in comps.iter().enumerate() {
        out.work += c.work;
        let part = Part { resource: c.resource.clone(), actual: act[i], remaining: rem[i] + c.recorded.map_or(0, |x| x.1), accrue: c.accrue };
        if let Some(r) = &c.resource {
            let cost = part.actual + part.remaining;
            out.assignments.push(AssignmentCost { resource: r.clone(), work: c.work, cost, actual: part.actual, actual_work: c.recorded.map(|x| x.2) });
        }
        out.parts.push(part);
    }
    out
}

/// Costs of every item, rolled up to summary tasks and the project (key ""), and resource loads.
pub(crate) fn costs(
    plan: &Plan,
    nodes: &BTreeMap<String, NodeResult>,
    rollups: &BTreeMap<String, (i64, i64)>,
    diags: &mut Vec<Diagnostic>,
) -> (BTreeMap<String, ItemCost>, BTreeMap<String, Load>) {
    let mut out: BTreeMap<String, ItemCost> = BTreeMap::new();
    if plan.assignments.is_empty() && plan.items.iter().all(|i| i.fixed_cost == 0 && i.actual_cost.is_none()) {
        return (out, BTreeMap::new());
    }
    let idx: BTreeMap<&str, &Item> = plan.items.iter().map(|i| (i.id.as_str(), i)).collect();
    let res = |id: &str| plan.resources.iter().find(|r| r.id == id);
    for it in plan.items.iter().filter(|i| i.kind != Kind::Summary) {
        let Some(n) = nodes.get(&it.id) else { continue };
        // Total duration: with re-estimation, what is done plus what remains.
        let done = (it.duration * it.percent + 50) / 100;
        let dur = if it.actual_start.is_some() { it.remaining.map_or(it.duration, |r| done + r) } else { it.duration };
        let p = done_pct(it);
        let resume = if it.actual_finish.is_some() { n.ef } else { n.resume.unwrap_or(n.es) };
        let cal = &plan.calendars[&it.calendar];
        let comps: Vec<Comp> = plan
            .assignments
            .iter()
            .filter(|a| a.task == it.id)
            .filter_map(|a| res(&a.resource).map(|r| comp(a, r, dur, n.es, resume, n.ef, p, it.actual_start.is_some(), cal)))
            .collect();
        let mut c = item_cost(comps, (it.fixed_cost, it.fixed_cost_accrual), p, it.actual_cost);
        c.span = Some((n.es, resume, n.ef));
        c.calendar = it.calendar.clone();
        out.insert(it.id.clone(), c);
    }
    // Assignments of a summary task (§7.9): they work its whole span, in its calendar, like a task with
    // that duration and the summary's progress.
    let mut own: Vec<(String, ItemCost)> = vec![];
    for it in plan.items.iter().filter(|i| i.kind == Kind::Summary) {
        let Some(&(s, f)) = rollups.get(&it.id) else { continue };
        if !plan.assignments.iter().any(|a| a.task == it.id) {
            continue;
        }
        let cal = &plan.calendars[&it.calendar];
        let dur = cal.work_between(s, f);
        let pct = summary_pct(plan, &it.id);
        let resume = if pct >= 100 { f } else { cal.add_work(s, share(dur, pct, 100)).min(f) };
        let comps: Vec<Comp> =
            plan.assignments.iter().filter(|a| a.task == it.id).filter_map(|a| res(&a.resource).map(|r| comp(a, r, dur, s, resume, f, pct, pct > 0, cal))).collect();
        let mut c = item_cost(comps, (0, Accrue::Prorated), pct, None);
        c.own = Some((c.cost, c.actual, pct));
        c.span = Some((s, resume, f));
        c.calendar = it.calendar.clone();
        own.push((it.id.clone(), c));
    }
    // What each leaf has and what each summary task owns rolls up to its summary tasks and the project.
    let mut sums: Vec<(String, [i64; 4])> = out.iter().map(|(k, v)| (k.clone(), [v.cost, v.actual, v.remaining, v.work])).collect();
    for (id, c) in own {
        sums.push((id.clone(), [c.cost, c.actual, c.remaining, c.work]));
        out.insert(id, c);
    }
    let add = |e: &mut ItemCost, x: &[i64; 4]| {
        e.cost += x[0];
        e.actual += x[1];
        e.remaining += x[2];
        e.work += x[3];
    };
    for (id, x) in sums {
        let mut cur = idx.get(id.as_str()).and_then(|i| i.parent.clone());
        let mut guard = 0;
        while let Some(p) = cur {
            add(out.entry(p.clone()).or_default(), &x);
            cur = idx.get(p.as_str()).and_then(|i| i.parent.clone());
            guard += 1;
            if guard > 64 {
                break;
            }
        }
        add(out.entry(String::new()).or_default(), &x);
    }
    let mut dates: BTreeMap<String, (i64, i64)> = nodes.iter().map(|(k, n)| (k.clone(), (n.es, n.ef))).collect();
    dates.extend(rollups.iter().map(|(k, v)| (k.clone(), *v)));
    let task_cal = |t: &str| &plan.calendars[&idx[t].calendar];
    let res_cal = |r: &Resource| &plan.calendars[r.calendar.as_ref().unwrap_or(&plan.calendar)];
    let l = loads(&plan.assignments, &plan.resources, &dates, &task_cal, &res_cal);
    for (rid, x) in &l {
        if let Some(first) = x.over_days.first() {
            let name = plan.resources.iter().find(|r| &r.id == rid).map_or(rid.as_str(), |r| r.name.as_str());
            diags.push(Diagnostic {
                code: "HIT-Q040",
                severity: "warning",
                path: format!("/resources/{rid}"),
                msg: crate::msg!("diag.overallocated", resource = name, days = x.over_days.len(), first = day_text(*first), peak = x.peak),
            });
        }
    }
    (out, l)
}

/// Project cost by origin: own resources, third parties and fixed costs (§7.9).
pub(crate) fn by_kind(s: &Schedule) -> (i64, i64, i64) {
    let ext: BTreeMap<&str, bool> = s.plan.resources.iter().map(|r| (r.id.as_str(), r.external)).collect();
    let (mut int, mut ex, mut fixed) = (0, 0, 0);
    for p in s.costs.values().flat_map(|c| &c.parts) {
        let v = p.actual + p.remaining;
        match p.resource.as_deref().map(|r| ext.get(r).copied().unwrap_or(false)) {
            None => fixed += v,
            Some(true) => ex += v,
            Some(false) => int += v,
        }
    }
    (int, ex, fixed)
}

/// Spreads `amount` over the working days of `[a, b)`: on the first, prorated by working minutes, or on the
/// last. Without working time, on the day of `fallback`.
fn spread(amount: i64, a: i64, b: i64, accrue: Accrue, cal: &Calendar, fallback: i64, into: &mut BTreeMap<i64, i64>) {
    if amount == 0 {
        return;
    }
    let days = if b > a { work_days(a, b, cal) } else { vec![] };
    if days.is_empty() {
        *into.entry(fallback.div_euclid(MIN_PER_DAY)).or_default() += amount;
        return;
    }
    match accrue {
        Accrue::Start => *into.entry(days[0].0).or_default() += amount,
        Accrue::End => *into.entry(days[days.len() - 1].0).or_default() += amount,
        Accrue::Prorated => {
            let w: Vec<i64> = days.iter().map(|d| d.1).collect();
            for ((d, _), v) in days.iter().zip(split(amount, &w)) {
                *into.entry(*d).or_default() += v;
            }
        }
    }
}

/// Cost by period (§7.9.1): for each resource and the fixed costs, what falls in each period (actual plus
/// remaining) and what of it is already spent; for the project, also the baseline (the planned value of
/// §7.12) and the running totals from the start of the project, which draw the S curve. Days are inclusive.
pub fn by_period(s: &Schedule, from: i64, to: i64, step: Step) -> Value {
    let plan = &s.plan;
    // Daily amounts per row ("" = fixed costs): forecast and actual.
    let mut rows: BTreeMap<String, (BTreeMap<i64, i64>, BTreeMap<i64, i64>)> = BTreeMap::new();
    for c in s.costs.values() {
        let Some((st, rs, fi)) = c.span else { continue };
        let cal = &plan.calendars[&c.calendar];
        for p in &c.parts {
            let row = rows.entry(p.resource.clone().unwrap_or_default()).or_default();
            // What is spent lies over the time already worked; what remains follows the accrual.
            let mut spent = BTreeMap::new();
            spread(p.actual, st, rs, Accrue::Prorated, cal, st, &mut spent);
            for (d, v) in spent {
                *row.0.entry(d).or_default() += v;
                *row.1.entry(d).or_default() += v;
            }
            let fb = if p.accrue == Accrue::End { fi } else { rs };
            spread(p.remaining, rs, fi, p.accrue, cal, fb, &mut row.0);
        }
    }
    // Baseline: the baseline cost of each leaf (and of a summary's own assignments) spread evenly over its
    // baseline dates, as the planned value of §7.12; a milestone counts on its finish.
    let mut base: BTreeMap<i64, i64> = BTreeMap::new();
    let has_base = plan.baseline.as_ref().is_some_and(|b| !b.costs.is_empty());
    if let Some(b) = plan.baseline.as_ref().filter(|_| has_base) {
        for it in &plan.items {
            let bc = if it.kind == Kind::Summary { b.own_costs.get(&it.id) } else { b.costs.get(&it.id) };
            let (Some(&bc), Some(&(bs, bf))) = (bc, b.items.get(&it.id)) else { continue };
            spread(bc, bs, bf, Accrue::Prorated, &plan.calendars[&it.calendar], bf, &mut base);
        }
    }
    let ps = periods(from, to, step);
    let per = |m: &BTreeMap<i64, i64>| -> Vec<i64> { ps.iter().map(|&(a, b)| m.range(a..=b).map(|x| x.1).sum()).collect() };
    let before = |m: &BTreeMap<i64, i64>| -> i64 { m.range(..from).map(|x| x.1).sum() };
    let running = |m: &BTreeMap<i64, i64>| -> Vec<Value> {
        let mut acc = before(m);
        per(m).into_iter().map(|v| {
            acc += v;
            money(acc)
        }).collect()
    };
    let cash = |v: Vec<i64>| -> Vec<Value> { v.into_iter().map(money).collect() };
    let (mut cost, mut actual): (BTreeMap<i64, i64>, BTreeMap<i64, i64>) = Default::default();
    let mut list = vec![];
    let order = plan.resources.iter().map(|r| (r.id.clone(), Some(r))).chain([(String::new(), None)]);
    for (id, r) in order {
        let Some((c, a)) = rows.get(&id) else { continue };
        for (d, v) in c {
            *cost.entry(*d).or_default() += v;
        }
        for (d, v) in a {
            *actual.entry(*d).or_default() += v;
        }
        let (kind, ty) = match r {
            None => ("fixed", "fixed"),
            Some(r) => (
                if r.external { "external" } else { "internal" },
                match r.rtype {
                    ResourceType::Work => "work",
                    ResourceType::Material => "material",
                    ResourceType::Cost => "cost",
                },
            ),
        };
        list.push(json!({"id": id, "name": r.map_or("", |r| r.name.as_str()), "kind": kind, "type": ty,
            "cost": cash(per(c)), "actual": cash(per(a)), "total": money(c.values().sum())}));
    }
    let day = |d: i64| format_instant(d * MIN_PER_DAY)[..10].to_string();
    let (int, ext, fixed) = by_kind(s);
    let total = s.costs.get("").cloned().unwrap_or_default();
    let mut totals = Map::new();
    for (k, v) in [("cost", total.cost), ("actual", total.actual), ("remaining", total.remaining), ("internal", int), ("external", ext), ("fixed", fixed)] {
        totals.insert(k.into(), money(v));
    }
    let mut out = json!({
        "periods": ps.iter().map(|&(a, b)| json!({"start": day(a), "end": day(b)})).collect::<Vec<_>>(),
        "rows": list,
        "cost": cash(per(&cost)),
        "actual": cash(per(&actual)),
        "cumCost": running(&cost),
        "cumActual": running(&actual),
    });
    if has_base {
        out["baseline"] = json!(cash(per(&base)));
        out["cumBaseline"] = json!(running(&base));
        totals.insert("baseline".into(), money(base.values().sum()));
    }
    out["totals"] = Value::Object(totals);
    if let Some(c) = &plan.currency {
        out["currency"] = json!(c);
    }
    if let Some(sd) = plan.status_date {
        out["statusDate"] = json!(format_instant(sd));
    }
    out
}

/// First and last day with cost or baseline cost: the default range of `by_period`.
pub fn cost_range(s: &Schedule) -> Option<(i64, i64)> {
    let mut lo = i64::MAX;
    let mut hi = i64::MIN;
    for c in s.costs.values() {
        if let Some((a, _, b)) = c.span {
            lo = lo.min(a.div_euclid(MIN_PER_DAY));
            hi = hi.max((b - 1).max(a).div_euclid(MIN_PER_DAY));
        }
    }
    if let Some(b) = &s.plan.baseline {
        for &(a, f) in b.items.values() {
            lo = lo.min(a.div_euclid(MIN_PER_DAY));
            hi = hi.max((f - 1).max(a).div_euclid(MIN_PER_DAY));
        }
    }
    (lo <= hi).then_some((lo, hi))
}
