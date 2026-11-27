// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Scheduling engine: pure forward and backward pass function (CPM).

use crate::calendar::{format_instant, Calendar};
use crate::hash::input_hash;
use crate::model::*;
use crate::resources::money;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const ENGINE: &str = concat!("hitos-core/", env!("CARGO_PKG_VERSION"));

#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    pub override_progress: bool,
    pub critical_slack: i64,
}

impl Options {
    /// Non-default options as `computed.options` (§7.1): `progressMode`, `criticalSlack` (working minutes).
    pub fn to_json(&self) -> Value {
        let mut o = serde_json::Map::new();
        if self.override_progress {
            o.insert("progressMode".into(), json!("override"));
        }
        if self.critical_slack != 0 {
            o.insert("criticalSlack".into(), json!(self.critical_slack));
        }
        Value::Object(o)
    }
}

#[derive(Clone, Debug)]
pub enum Driver {
    ProjectStart,
    StatusDate,
    Actual,
    Constraint(ConstraintType),
    Link(usize),
    /// Leveling delay (§7.13).
    Leveling,
}

#[derive(Clone, Debug)]
pub struct NodeResult {
    pub es: i64,
    pub ef: i64,
    pub ls: i64,
    pub lf: i64,
    pub total: i64,
    pub free: i64,
    pub driver: Driver,
    /// Task started and not finished: instant when the remaining work resumes (§7.7).
    pub resume: Option<i64>,
    /// Task with leveling delay: early start it would have without it (§7.13).
    pub undelayed: Option<i64>,
}

pub struct Schedule {
    pub plan: Plan,
    pub nodes: BTreeMap<String, NodeResult>,
    pub rollups: BTreeMap<String, (i64, i64)>,
    pub finish: i64,
    pub critical: Vec<String>,
    pub diagnostics: Vec<Diagnostic>,
    pub costs: BTreeMap<String, ItemCost>,
    pub loads: BTreeMap<String, crate::resources::Load>,
    /// Options it was calculated with (§7.1); non-default ones are recorded in `computed.options`.
    pub opt: Options,
}

pub use crate::cost::ItemCost;

/// Earned value of an item (§7.12), in cents: planned, earned, actual and budget (BAC).
#[derive(Clone, Copy, Debug, Default)]
pub struct Earned {
    pub pv: i64,
    pub ev: i64,
    pub ac: i64,
    pub bac: i64,
}

/// Integer division rounded to nearest (halves away from zero).
fn rdiv(a: i64, b: i64) -> i64 {
    let (a, b) = if b < 0 { (-a, -b) } else { (a, b) };
    if a >= 0 {
        (2 * a + b) / (2 * b)
    } else {
        -((-2 * a + b) / (2 * b))
    }
}

impl Earned {
    /// `computed` fields (§4.12): variances, indices with two decimals and estimate at completion.
    fn fields(&self, m: &mut Map<String, Value>) {
        let ratio = |a: i64, b: i64| if b == 0 { Value::Null } else { json!(rdiv(a * 100, b) as f64 / 100.0) };
        // EAC = AC + (BAC − EV) / CPI; with nothing earned or no actual cost, the remainder is worth the budget.
        let eac = if self.ev > 0 && self.ac > 0 { self.ac + rdiv((self.bac - self.ev) * self.ac, self.ev) } else { self.ac + self.bac - self.ev };
        m.insert("plannedValue".into(), money(self.pv));
        m.insert("earnedValue".into(), money(self.ev));
        m.insert("scheduleVariance".into(), money(self.ev - self.pv));
        m.insert("earnedCostVariance".into(), money(self.ev - self.ac));
        m.insert("spi".into(), ratio(self.ev, self.pv));
        m.insert("cpi".into(), ratio(self.ev, self.ac));
        m.insert("eac".into(), money(eac));
        m.insert("vac".into(), money(self.bac - eac));
    }
}

/// Progress of an item for costs and earned value: 100 finished, its % if started, 0 not started.
pub(crate) fn done_pct(it: &Item) -> i64 {
    if it.actual_finish.is_some() {
        100
    } else if it.actual_start.is_some() {
        it.percent
    } else {
        0
    }
}

/// Progress of a summary task (§7.9): mean of its tasks weighted by duration; with no duration, 100 if
/// all its tasks and milestones finished and 0 otherwise.
pub(crate) fn summary_pct(plan: &Plan, id: &str) -> i64 {
    let mut kids: BTreeMap<&str, Vec<&Item>> = BTreeMap::new();
    for it in &plan.items {
        if let Some(p) = &it.parent {
            kids.entry(p.as_str()).or_default().push(it);
        }
    }
    let (mut num, mut den, mut all_done, mut any) = (0i64, 0i64, true, false);
    let mut stack = vec![id];
    while let Some(x) = stack.pop() {
        for it in kids.get(x).into_iter().flatten() {
            if it.kind == Kind::Summary {
                stack.push(it.id.as_str());
                continue;
            }
            any = true;
            all_done &= it.actual_finish.is_some();
            num += it.duration * done_pct(it);
            den += it.duration;
        }
    }
    if den > 0 {
        (num + den / 2) / den
    } else if any && all_done {
        100
    } else {
        0
    }
}


/// Deterministic topological order (Kahn, ties by ID) or the cycle found.
fn topo(ids: &[&str], links: &[(&str, &str)]) -> Result<Vec<String>, Vec<String>> {
    let mut indeg: BTreeMap<&str, usize> = ids.iter().map(|i| (*i, 0)).collect();
    let mut out: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (a, b) in links {
        *indeg.get_mut(b).unwrap() += 1;
        out.entry(a).or_default().push(b);
    }
    let mut ready: BTreeSet<&str> = indeg.iter().filter(|(_, n)| **n == 0).map(|(k, _)| *k).collect();
    let mut order = Vec::with_capacity(ids.len());
    while let Some(n) = ready.pop_first() {
        order.push(n.to_string());
        for m in out.get(n).into_iter().flatten() {
            let e = indeg.get_mut(m).unwrap();
            *e -= 1;
            if *e == 0 {
                ready.insert(m);
            }
        }
    }
    if order.len() == ids.len() {
        return Ok(order);
    }
    // What remains has pending inputs, but may be after the cycle and not in it: walk
    // backwards through pending predecessors, which always exist, until an item repeats.
    let left: BTreeSet<&str> = indeg.iter().filter(|(_, n)| **n > 0).map(|(k, _)| *k).collect();
    let mut preds: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (a, b) in links {
        if left.contains(a) && left.contains(b) {
            preds.entry(b).or_default().push(a);
        }
    }
    let mut cur = *left.iter().next().unwrap();
    let mut path: Vec<&str> = vec![];
    loop {
        if let Some(pos) = path.iter().position(|x| *x == cur) {
            let mut cycle: Vec<String> = path[pos..].iter().rev().map(|s| s.to_string()).collect();
            cycle.push(cycle[0].clone());
            return Err(cycle);
        }
        path.push(cur);
        cur = preds[cur].iter().min().copied().unwrap();
    }
}

fn lag_minutes(l: &Link, pred_dur: i64) -> i64 {
    match l.lag {
        Lag::Minutes(m) => m,
        // Round to the nearest minute; ties go away from zero.
        Lag::Percent(p) => {
            let n = pred_dur * p;
            (n + if n >= 0 { 50 } else { -50 }) / 100
        }
    }
}

/// Early dates, driving factor and resume point of each item.
type Forward = (BTreeMap<String, (i64, i64)>, BTreeMap<String, Driver>, BTreeMap<String, i64>, BTreeMap<String, i64>);

struct Ctx<'a> {
    plan: &'a Plan,
    idx: BTreeMap<&'a str, &'a Item>,
    preds: BTreeMap<&'a str, Vec<usize>>,
    succs: BTreeMap<&'a str, Vec<usize>>,
    opt: Options,
}

impl<'a> Ctx<'a> {
    fn cal(&self, id: &str) -> &'a Calendar {
        &self.plan.calendars[&self.idx[id].calendar]
    }
    fn lag_cal(&self, l: &Link) -> &'a Calendar {
        match &l.lag_calendar {
            Some(c) => &self.plan.calendars[c],
            None => self.cal(&l.to),
        }
    }

    /// Early start allowed by a relation.
    fn link_start(&self, i: usize, d: &BTreeMap<String, (i64, i64)>, dur: i64) -> i64 {
        let l = &self.plan.links[i];
        let (pes, pef) = d[&l.from];
        let lag = lag_minutes(l, self.idx[l.from.as_str()].duration);
        let lc = self.lag_cal(l);
        let cal = self.cal(&l.to);
        match l.kind {
            LinkType::FS => lc.add_work(pef, lag),
            LinkType::SS => lc.add_work(pes, lag),
            LinkType::FF => cal.sub_work(lc.add_work(pef, lag), dur),
            LinkType::SF => cal.sub_work(lc.add_work(pes, lag), dur),
        }
    }

    fn forward(&self, order: &[String], pinned: &BTreeMap<String, i64>) -> Forward {
        let mut d = BTreeMap::new();
        let mut drivers = BTreeMap::new();
        let mut resumes = BTreeMap::new();
        let mut undelayed = BTreeMap::new();
        let status = self.plan.status_date;
        for id in order {
            let it = self.idx[id.as_str()];
            let cal = self.cal(id);
            let dur = it.duration;
            let done = it.actual_finish.is_some();
            let norm = |t: i64| if dur > 0 { cal.next_work(t) } else { t };

            if let (Some(s), Some(f)) = (it.actual_start, it.actual_finish) {
                d.insert(id.clone(), (norm(s), if dur > 0 { cal.prev_work(f) } else { norm(s) }));
                drivers.insert(id.clone(), Driver::Actual);
                continue;
            }

            let mut bound = norm(cal.next_work(self.plan.start));
            let mut driver = Driver::ProjectStart;
            let mut raise = |t: i64, dr: Driver, bound: &mut i64| {
                if t > *bound {
                    *bound = t;
                    driver = dr;
                }
            };
            for &i in self.preds.get(id.as_str()).into_iter().flatten() {
                if !self.plan.links[i].info {
                    let t = norm(self.link_start(i, &d, dur));
                    raise(t, Driver::Link(i), &mut bound);
                }
            }
            match (it.constraint, it.constraint_at) {
                (ConstraintType::Snet, Some(t)) => raise(norm(t), Driver::Constraint(it.constraint), &mut bound),
                (ConstraintType::Fnet, Some(t)) => raise(norm(cal.sub_work(t, dur)), Driver::Constraint(it.constraint), &mut bound),
                _ => {}
            }
            if let Some(&t) = pinned.get(id) {
                raise(t, Driver::Constraint(ConstraintType::Alap), &mut bound);
            }
            let fixed = match (it.constraint, it.constraint_at) {
                (ConstraintType::Mso, Some(t)) => Some(norm(t)),
                (ConstraintType::Mfo, Some(t)) => Some(norm(cal.sub_work(cal.prev_work(t), dur))),
                _ => None,
            };

            // Actual progress: the remainder respects the status date.
            if let Some(astart) = it.actual_start.map(norm) {
                // What is done counts from the actual start; the remainder follows it.
                let done_work = (dur * it.percent + 50) / 100;
                let remaining = it.remaining.unwrap_or(dur - done_work);
                let mut resume = cal.add_work(astart, done_work);
                let mut dr = Driver::Actual;
                if let Some(s) = status {
                    if s > resume {
                        resume = s;
                        dr = Driver::StatusDate;
                    }
                }
                if !self.opt.override_progress && bound > resume {
                    resume = bound;
                    dr = driver.clone();
                }
                d.insert(id.clone(), (astart, cal.add_work(resume, remaining)));
                drivers.insert(id.clone(), dr);
                resumes.insert(id.clone(), resume);
                continue;
            }
            if let Some(s) = status {
                if !done && dur > 0 {
                    raise(norm(s), Driver::StatusDate, &mut bound);
                }
            }
            let es = match fixed {
                Some(t) => {
                    driver = Driver::Constraint(it.constraint);
                    t
                }
                // The leveling delay is elapsed time and is added to the start allowed by
                // relations and constraints; if it falls in non-working time, it moves to the next working time.
                None if it.leveling_delay > 0 => {
                    driver = Driver::Leveling;
                    undelayed.insert(id.clone(), bound);
                    norm(bound + it.leveling_delay)
                }
                None => bound,
            };
            d.insert(id.clone(), (es, cal.add_work(es, dur)));
            drivers.insert(id.clone(), driver);
        }
        (d, drivers, resumes, undelayed)
    }

    fn backward(&self, order: &[String], d: &BTreeMap<String, (i64, i64)>, finish: i64) -> BTreeMap<String, (i64, i64)> {
        let mut r: BTreeMap<String, (i64, i64)> = BTreeMap::new();
        for id in order.iter().rev() {
            let it = self.idx[id.as_str()];
            let cal = self.cal(id);
            let dur = it.duration;
            let mut lf = finish;
            for &i in self.succs.get(id.as_str()).into_iter().flatten() {
                let l = &self.plan.links[i];
                if l.info {
                    continue;
                }
                let (mut sls, mut slf) = r[&l.to];
                // A successor delayed by leveling waits that time after what this relation allows:
                // the latest it can start without the delay is the last working instant `w`
                // with next-working(w + delay) ≤ its late start.
                let su = self.idx[l.to.as_str()];
                if su.leveling_delay > 0 && su.actual_start.is_none() && !matches!(su.constraint, ConstraintType::Mso | ConstraintType::Mfo) {
                    let sc = self.cal(&l.to);
                    let x = sls - su.leveling_delay;
                    sls = if su.duration == 0 || sc.next_work(x) == x { x } else { sc.prev_work(x) - 1 };
                    slf = sc.add_work(sls, su.duration);
                }
                let lag = lag_minutes(l, dur);
                let lc = self.lag_cal(l);
                let v = match l.kind {
                    LinkType::FS => lc.sub_work(sls, lag),
                    LinkType::FF => lc.sub_work(slf, lag),
                    LinkType::SS => cal.add_work(lc.sub_work(sls, lag), dur),
                    LinkType::SF => cal.add_work(lc.sub_work(slf, lag), dur),
                };
                lf = lf.min(v);
            }
            match (it.constraint, it.constraint_at) {
                (ConstraintType::Snlt, Some(t)) => lf = lf.min(cal.add_work(t, dur)),
                (ConstraintType::Fnlt, Some(t)) => lf = lf.min(t),
                (ConstraintType::Mso | ConstraintType::Mfo, Some(_)) => lf = lf.min(d[id].1),
                _ => {}
            }
            if let Some(t) = it.deadline {
                lf = lf.min(t);
            }
            if dur > 0 {
                lf = cal.prev_work(lf);
            }
            r.insert(id.clone(), (cal.sub_work(lf, dur), lf));
        }
        r
    }
}

/// Computes the plan. Graph errors come back in `Err`.
pub fn schedule(plan: Plan, opt: Options) -> Result<Schedule, Vec<Diagnostic>> {
    let work: Vec<&str> = plan.items.iter().filter(|i| i.kind != Kind::Summary).map(|i| i.id.as_str()).collect();
    let pairs: Vec<(&str, &str)> = plan.links.iter().map(|l| (l.from.as_str(), l.to.as_str())).collect();
    let order = topo(&work, &pairs).map_err(|cycle| {
        vec![Diagnostic {
            code: "HIT-G001",
            severity: "error",
            path: "/links".into(),
            msg: crate::msg!("diag.cycle", chain = cycle.join(" → ")),
        }]
    })?;

    let mut diagnostics = Vec::new();
    let (nodes, finish, critical, rollups) = {
        let mut ctx = Ctx {
            plan: &plan,
            idx: plan.items.iter().map(|i| (i.id.as_str(), i)).collect(),
            preds: BTreeMap::new(),
            succs: BTreeMap::new(),
            opt,
        };
        for (i, l) in plan.links.iter().enumerate() {
            ctx.preds.entry(l.to.as_str()).or_default().push(i);
            ctx.succs.entry(l.from.as_str()).or_default().push(i);
        }
        let mut pinned = BTreeMap::new();
        let (mut early, mut drivers, mut resumes, mut undelayed) = ctx.forward(&order, &pinned);
        // The plan finish is that of its own items: those from other plans have fixed dates (§5.5).
        let end = |e: &BTreeMap<String, (i64, i64)>| {
            e.iter().filter(|(k, _)| !ctx.idx[k.as_str()].external).map(|x| x.1 .1).max().or_else(|| e.values().map(|x| x.1).max()).unwrap_or(plan.start)
        };
        let mut finish = end(&early);
        let late = ctx.backward(&order, &early, finish);
        // ALAP moves to its late dates and successors are recomputed from there.
        for id in &order {
            let it = ctx.idx[id.as_str()];
            if it.constraint == ConstraintType::Alap && it.actual_start.is_none() {
                pinned.insert(id.clone(), late[id].0);
            }
        }
        if !pinned.is_empty() {
            (early, drivers, resumes, undelayed) = ctx.forward(&order, &pinned);
            finish = end(&early);
        }
        let late = ctx.backward(&order, &early, finish);

        let mut nodes = BTreeMap::new();
        for id in &order {
            let cal = ctx.cal(id);
            let (es, ef) = early[id];
            let (ls, lf) = late[id];
            let dur = ctx.idx[id.as_str()].duration;
            let total = if dur > 0 { cal.work_between(ef, lf) } else { cal.work_between(es, ls) };
            let mut free = cal.work_between(ef, finish);
            for &i in ctx.succs.get(id.as_str()).into_iter().flatten() {
                let l = &plan.links[i];
                if l.info {
                    continue;
                }
                let (ses, sef) = early[&l.to];
                let lag = lag_minutes(l, dur);
                let lc = ctx.lag_cal(l);
                let room = match l.kind {
                    LinkType::FS => cal.work_between(ef, lc.sub_work(ses, lag)),
                    LinkType::SS => cal.work_between(es, lc.sub_work(ses, lag)),
                    LinkType::FF => cal.work_between(ef, lc.sub_work(sef, lag)),
                    LinkType::SF => cal.work_between(es, lc.sub_work(sef, lag)),
                };
                free = free.min(room);
            }
            nodes.insert(
                id.clone(),
                NodeResult { es, ef, ls, lf, total, free: free.max(0), driver: drivers[id].clone(), resume: resumes.get(id).copied(), undelayed: undelayed.get(id).copied() },
            );
        }

        for id in &order {
            let n = &nodes[id];
            let it = ctx.idx[id.as_str()];
            if n.total < 0 {
                let hard = matches!(it.constraint, ConstraintType::Mso | ConstraintType::Mfo);
                diagnostics.push(Diagnostic {
                    code: "HIT-C010",
                    severity: if hard { "error" } else { "warning" },
                    path: format!("/items/{id}"),
                    // In days of the task's calendar, with one decimal: "2400 minutes" means nothing to anyone.
                    msg: crate::msg!("diag.negative_slack", id = id,
                        days = format!("{}", (-n.total as f64 / ctx.cal(id).minutes_per_day.max(1) as f64 * 10.0).round() / 10.0)),
                });
            }
        }

        // Order by start and, on ties, by the graph's logical order.
        let mut critical: Vec<(i64, usize, String)> = order
            .iter()
            .enumerate()
            .filter(|(_, id)| nodes[*id].total <= opt.critical_slack && ctx.idx[id.as_str()].actual_finish.is_none() && !ctx.idx[id.as_str()].external)
            .map(|(k, id)| (nodes[id].es, k, id.clone()))
            .collect();
        critical.sort();
        let critical = critical.into_iter().map(|x| x.2).collect();
        let rollups = rollup(&plan, &nodes);
        (nodes, finish, critical, rollups)
    };
    let (costs, loads) = crate::cost::costs(&plan, &nodes, &rollups, &mut diagnostics);

    Ok(Schedule { plan, nodes, rollups, finish, critical, diagnostics, costs, loads, opt })
}

fn rollup(plan: &Plan, nodes: &BTreeMap<String, NodeResult>) -> BTreeMap<String, (i64, i64)> {
    let mut out: BTreeMap<String, (i64, i64)> = BTreeMap::new();
    let parent: BTreeMap<&str, &str> = plan
        .items
        .iter()
        .filter_map(|i| i.parent.as_deref().map(|p| (i.id.as_str(), p)))
        .collect();
    for (id, n) in nodes {
        let mut cur = id.as_str();
        while let Some(&p) = parent.get(cur) {
            let e = out.entry(p.to_string()).or_insert((n.es, n.ef));
            e.0 = e.0.min(n.es);
            e.1 = e.1.max(n.ef);
            cur = p;
        }
    }
    out
}

impl Schedule {
    /// Remaining work of a task or milestone, in working minutes of its calendar: 0 if finished;
    /// from the resume point to the finish if started; its duration if not started.
    pub fn remaining(&self, id: &str) -> Option<i64> {
        let n = self.nodes.get(id)?;
        let it = self.plan.items.iter().find(|i| i.id == id)?;
        Some(self.remaining_of(it, n))
    }

    fn remaining_of(&self, it: &Item, n: &NodeResult) -> i64 {
        match (it.actual_finish, n.resume) {
            (Some(_), _) => 0,
            (None, Some(r)) => self.plan.calendars[&it.calendar].work_between(r, n.ef),
            (None, None) => it.duration,
        }
    }

    /// Computed start and finish of a task, milestone or summary task.
    pub fn dates(&self, id: &str) -> Option<(i64, i64)> {
        self.nodes.get(id).map(|n| (n.es, n.ef)).or_else(|| self.rollups.get(id).copied())
    }

    fn driver_json(&self, d: &Driver) -> Value {
        match d {
            Driver::ProjectStart => json!({"kind": "project_start"}),
            Driver::StatusDate => json!({"kind": "status_date"}),
            Driver::Actual => json!({"kind": "actual"}),
            Driver::Constraint(c) => json!({"kind": "constraint", "type": c.as_str()}),
            Driver::Link(i) => {
                let l = &self.plan.links[*i];
                json!({"kind": "link", "from": l.from, "type": l.kind.as_str()})
            }
            Driver::Leveling => json!({"kind": "leveling"}),
        }
    }

    /// Earned value (§7.12): with a status date and an active baseline with costs. Each leaf with cost in the
    /// baseline, its summary tasks and the project (key ""). The actual cost of new leaves also rolls up.
    pub fn earned_value(&self) -> BTreeMap<String, Earned> {
        let mut out: BTreeMap<String, Earned> = BTreeMap::new();
        let (Some(bl), Some(sd)) = (&self.plan.baseline, self.plan.status_date) else { return out };
        if bl.costs.is_empty() {
            return out;
        }
        let idx: BTreeMap<&str, &Item> = self.plan.items.iter().map(|i| (i.id.as_str(), i)).collect();
        for it in self.plan.items.iter().filter(|i| i.kind != Kind::Summary && !i.external) {
            let ac = self.costs.get(&it.id).map_or(0, |c| c.actual);
            let mut e = Earned { ac, ..Default::default() };
            if let Some(&bc) = bl.costs.get(&it.id) {
                e.bac = bc;
                e.pv = match bl.items.get(&it.id) {
                    Some(&(bs, bf)) if bf >= bs => {
                        let cal = &self.plan.calendars[&it.calendar];
                        let total = cal.work_between(bs, bf);
                        if total <= 0 {
                            if sd >= bf { bc } else { 0 }
                        } else {
                            rdiv(bc * cal.work_between(bs, sd.clamp(bs, bf)), total)
                        }
                    }
                    _ => 0,
                };
                let pct = if it.actual_finish.is_some() { 100 } else if it.actual_start.is_some() { it.percent } else { 0 };
                e.ev = rdiv(bc * pct, 100);
                out.insert(it.id.clone(), e);
            }
            let up = std::iter::successors(it.parent.clone(), |p| idx.get(p.as_str()).and_then(|i| i.parent.clone())).take(64);
            for k in std::iter::once(String::new()).chain(up) {
                let x = out.entry(k).or_default();
                x.pv += e.pv;
                x.ev += e.ev;
                x.ac += e.ac;
                x.bac += e.bac;
            }
        }
        // Own assignments of a summary task (§7.9, §7.12): like a task with the summary's span in the
        // baseline, its `ownCost` as budget and the summary's progress.
        for it in self.plan.items.iter().filter(|i| i.kind == Kind::Summary && !i.external) {
            let Some((_, ac, pct)) = self.costs.get(&it.id).and_then(|c| c.own) else { continue };
            let mut e = Earned { ac, ..Default::default() };
            if let Some(&bc) = bl.own_costs.get(&it.id) {
                e.bac = bc;
                e.pv = match bl.items.get(&it.id) {
                    Some(&(bs, bf)) if bf > bs => {
                        let cal = &self.plan.calendars[&it.calendar];
                        let total = cal.work_between(bs, bf);
                        if total <= 0 { if sd >= bf { bc } else { 0 } } else { rdiv(bc * cal.work_between(bs, sd.clamp(bs, bf)), total) }
                    }
                    _ => 0,
                };
                e.ev = rdiv(bc * pct, 100);
            }
            let up = std::iter::successors(Some(it.id.clone()), |p| idx.get(p.as_str()).and_then(|i| i.parent.clone())).take(64);
            for k in std::iter::once(String::new()).chain(up) {
                let x = out.entry(k).or_default();
                x.pv += e.pv;
                x.ev += e.ev;
                x.ac += e.ac;
                x.bac += e.bac;
            }
        }
        out
    }

    /// `computed` block, sealed with the document's fingerprint.
    pub fn to_computed(&self, doc: &Value) -> Value {
        // Project finish in the baseline: the latest finish it stores.
        let baseline_finish = self.plan.baseline.as_ref().and_then(|b| b.items.values().map(|x| x.1).max());
        let mut items = Map::new();
        let critical: BTreeSet<&String> = self.critical.iter().collect();
        for it in &self.plan.items {
            if let Some(n) = self.nodes.get(&it.id) {
                let cal = &self.plan.calendars[&it.calendar];
                let day = cal.minutes_per_day.max(1);
                items.insert(
                    it.id.clone(),
                    json!({
                        "start": format_instant(n.es),
                        "finish": format_instant(n.ef),
                        "lateStart": format_instant(n.ls),
                        "lateFinish": format_instant(n.lf),
                        "totalSlackMinutes": n.total,
                        "freeSlackMinutes": n.free,
                        "totalSlackDays": n.total as f64 / day as f64,
                        "critical": critical.contains(&it.id),
                        "driver": self.driver_json(&n.driver),
                        "remainingMinutes": self.remaining_of(it, n),
                    }),
                );
                if let (Some(r), Some(Value::Object(m))) = (n.resume, items.get_mut(&it.id)) {
                    m.insert("resume".into(), json!(format_instant(r)));
                }
            } else if let Some((a, b)) = self.rollups.get(&it.id) {
                items.insert(it.id.clone(), json!({"start": format_instant(*a), "finish": format_instant(*b), "summary": true}));
            }
            if let (Some(c), Some(Value::Object(m))) = (self.costs.get(&it.id), items.get_mut(&it.id)) {
                m.insert("cost".into(), money(c.cost));
                m.insert("actualCost".into(), money(c.actual));
                m.insert("remainingCost".into(), money(c.remaining));
                if c.work > 0 {
                    m.insert("workHours".into(), json!(c.work as f64 / 60.0));
                }
                if !c.assignments.is_empty() {
                    let a: Vec<Value> = c
                        .assignments
                        .iter()
                        .map(|a| {
                            let mut v = json!({"resource": a.resource, "workHours": a.work as f64 / 60.0, "cost": money(a.cost), "actualCost": money(a.actual)});
                            if let Some(w) = a.actual_work {
                                v["actualWorkHours"] = json!(w as f64 / 60.0);
                            }
                            v
                        })
                        .collect();
                    m.insert("assignments".into(), json!(a));
                }
                if let Some(bc) = self.plan.baseline.as_ref().and_then(|b| b.costs.get(&it.id)) {
                    m.insert("baselineCost".into(), money(*bc));
                    m.insert("costVariance".into(), money(c.cost - bc));
                }
            }
            // Variance against the active baseline, in working days of the item's calendar; positive = late.
            if let (Some(bl), Some(Value::Object(m))) = (&self.plan.baseline, items.get_mut(&it.id)) {
                if let Some(&(bs, bf)) = bl.items.get(&it.id) {
                    let cal = &self.plan.calendars[&it.calendar];
                    let day = cal.minutes_per_day.max(1) as f64;
                    let (s, f) = self.dates(&it.id).unwrap();
                    m.insert("baselineStart".into(), json!(format_instant(bs)));
                    m.insert("baselineFinish".into(), json!(format_instant(bf)));
                    m.insert("startVarianceDays".into(), json!(cal.work_between(bs, s) as f64 / day));
                    m.insert("finishVarianceDays".into(), json!(cal.work_between(bf, f) as f64 / day));
                }
            }
        }
        let earned = self.earned_value();
        for (id, e) in earned.iter().filter(|(k, e)| !k.is_empty() && e.bac > 0) {
            if let Some(Value::Object(m)) = items.get_mut(id) {
                e.fields(m);
            }
        }
        // Row number (outline order), the one interfaces show and predecessors read.
        for (n, id) in crate::model::outline_order(doc).into_iter().enumerate() {
            if let Value::Object(m) = items.entry(id.to_string()).or_insert_with(|| json!({})) {
                m.insert("row".into(), json!(n + 1));
            }
        }
        let mut out = json!({
            "engine": ENGINE,
            "inputHash": input_hash(doc),
            "options": self.opt.to_json(),
            "finish": format_instant(self.finish),
            "baseline": self.plan.baseline.as_ref().map(|b| b.id.clone()),
            "baselineFinish": baseline_finish.map(format_instant),
            "finishVarianceDays": baseline_finish.map(|f| {
                let cal = &self.plan.calendars[&self.plan.calendar];
                cal.work_between(f, self.finish) as f64 / cal.minutes_per_day.max(1) as f64
            }),
            "criticalPath": self.critical,
            "items": items,
        });
        // Resolved calendars (inheritance, hours per day, effective exceptions): the CLI and viewer show them without recomputing.
        let cals: Map<String, Value> = self
            .plan
            .calendar_info
            .iter()
            .filter(|(k, _)| k.as_str() != "standard" || self.plan.calendar == "standard")
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        out["calendars"] = Value::Object(cals);
        if let Some(c) = self.costs.get("") {
            out["cost"] = money(c.cost);
            out["actualCost"] = money(c.actual);
            out["workHours"] = json!(c.work as f64 / 60.0);
            let (int, ext, fixed) = crate::cost::by_kind(self);
            out["costByKind"] = json!({"internal": money(int), "external": money(ext), "fixed": money(fixed)});
            if let Some(cur) = &self.plan.currency {
                out["currency"] = json!(cur);
            }
            if let Some(b) = &self.plan.baseline {
                let leaf = |k: &String| self.plan.items.iter().any(|i| &i.id == k && i.kind != Kind::Summary);
                if !b.costs.is_empty() {
                    let bc: i64 = b.costs.iter().filter(|(k, _)| leaf(k)).map(|(_, v)| v).sum();
                    out["baselineCost"] = money(bc);
                    out["costVariance"] = money(c.cost - bc);
                }
            }
        }
        if let (Some(e), Value::Object(m)) = (earned.get("").filter(|e| e.bac > 0), &mut out) {
            e.fields(m);
        }
        if !self.loads.is_empty() {
            // Assignments of leaves and the own ones of summary tasks (the only ones a summary lists).
            let mut per: BTreeMap<&str, (i64, i64)> = BTreeMap::new();
            for it in &self.plan.items {
                for a in self.costs.get(&it.id).map_or(&[][..], |c| &c.assignments[..]) {
                    let e = per.entry(a.resource.as_str()).or_default();
                    e.0 += a.cost;
                    e.1 += a.actual;
                }
            }
            let r: Map<String, Value> = self
                .loads
                .iter()
                .map(|(k, l)| {
                    let (cost, actual) = per.get(k.as_str()).copied().unwrap_or_default();
                    let mut v = json!({"workHours": l.work as f64 / 60.0, "cost": money(cost), "actualCost": money(actual),
                        "peakPercent": l.peak, "overallocatedDays": l.over_days.len()});
                    if let Some(f) = l.over_days.first() {
                        v["firstOverallocation"] = json!(crate::resources::day_text(*f));
                    }
                    (k.clone(), v)
                })
                .collect();
            out["resources"] = Value::Object(r);
        }
        out
    }
}

/// Computes a document and returns a copy with `computed` updated.
pub fn schedule_document(doc: &Value, opt: Options) -> Result<(Value, Vec<Diagnostic>), Vec<Diagnostic>> {
    // With references to other plans (§5.5) it computes with what their cache holds.
    if crate::reference::uses_references(doc) {
        return crate::reference::schedule_with(doc, &BTreeMap::new(), opt);
    }
    let (plan, mut diags) = parse_plan(doc);
    let Some(plan) = plan else {
        return Err(diags);
    };
    let s = schedule(plan, opt)?;
    let computed = s.to_computed(doc);
    diags.extend(s.diagnostics);
    let mut out = doc.clone();
    out.as_object_mut().unwrap().insert("computed".into(), computed);
    Ok((out, diags))
}
