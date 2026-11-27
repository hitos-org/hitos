// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Resources, assignments and costs. Money is in integer cents and units in thousandths,
//! so the computation is exact and deterministic.

use crate::calendar::{format_instant, Calendar, MIN_PER_DAY};
use crate::model::{Diagnostic, Item, Kind};
use crate::msg;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceType {
    /// People or teams: they work hours.
    Work,
    /// Consumed by quantity (m³, kg…).
    Material,
    /// An amount per assignment (travel, license).
    Cost,
}

#[derive(Clone, Debug)]
pub struct Rate {
    /// From when this rate applies (minutes); the first one applies from always.
    pub from: i64,
    pub hour: i64,
    /// Hourly rate of overtime work (cents).
    pub overtime: i64,
    pub per_use: i64,
    pub per_unit: i64,
}

/// When a cost falls in time (§7.9): at the start, spread over the work, or at the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Accrue {
    Start,
    #[default]
    Prorated,
    End,
}

impl Accrue {
    pub fn parse(v: Option<&Value>) -> Option<Accrue> {
        match v.map(|v| v.as_str()) {
            None => Some(Accrue::Prorated),
            Some(Some("start")) => Some(Accrue::Start),
            Some(Some("prorated")) => Some(Accrue::Prorated),
            Some(Some("end")) => Some(Accrue::End),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Resource {
    pub id: String,
    pub name: String,
    pub rtype: ResourceType,
    pub external: bool,
    pub calendar: Option<String>,
    /// Capacity in thousandths: 1000 = one full-time person.
    pub max_units: i64,
    /// Capacity by periods: (first day, last day, thousandths); the last one containing the day wins.
    pub availability: Vec<(Option<i64>, Option<i64>, i64)>,
    pub rates: Vec<Rate>,
    /// When its cost falls in time (`accrue`).
    pub accrue: Accrue,
}

impl Resource {
    /// Capacity of the resource on a day (in thousandths).
    pub fn units_on(&self, day: i64) -> i64 {
        self.availability
            .iter()
            .rev()
            .find(|(a, b, _)| a.map_or(true, |a| day >= a) && b.map_or(true, |b| day <= b))
            .map_or(self.max_units, |x| x.2)
    }
}

#[derive(Clone, Debug)]
pub struct Assignment {
    pub task: String,
    pub resource: String,
    /// Work resources: allocation in thousandths (500 = 50 %).
    pub units: i64,
    /// Materials: quantity in thousandths of its unit.
    pub quantity: i64,
    /// Cost resources: amount in cents.
    pub amount: i64,
    /// Work resources: minutes of the work paid at the overtime rate (`overtimeWork`, hours).
    pub overtime: i64,
    /// Work resources: minutes actually worked (`actualWork`, hours), if recorded.
    pub actual_work: Option<i64>,
}

fn err(code: &'static str, path: String, msg: crate::i18n::Msg) -> Diagnostic {
    Diagnostic::error(code, path, msg)
}

/// Amount in the project currency → cents.
pub fn cents(v: &Value) -> Option<i64> {
    let f = v.as_f64()?;
    f.is_finite().then(|| (f * 100.0).round() as i64)
}

/// `1`, `0.5`, `"50%"` → thousandths.
pub fn milli(v: &Value) -> Option<i64> {
    if let Some(s) = v.as_str() {
        let p: f64 = s.trim().strip_suffix('%')?.trim().parse().ok()?;
        return Some((p * 10.0).round() as i64);
    }
    let f = v.as_f64()?;
    f.is_finite().then(|| (f * 1000.0).round() as i64)
}

pub fn money(c: i64) -> Value {
    json!(c as f64 / 100.0)
}

pub fn parse_resources(
    doc: &Value,
    calendars: &BTreeMap<String, Calendar>,
    start_instant: fn(&str) -> Option<i64>,
    d: &mut Vec<Diagnostic>,
) -> Vec<Resource> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for (i, r) in doc.get("resources").and_then(Value::as_array).into_iter().flatten().enumerate() {
        let path = format!("/resources/{i}");
        let Some(id) = r.get("id").and_then(Value::as_str) else {
            d.push(err("HIT-E030", format!("{path}/id"), msg!("diag.resource_no_id")));
            continue;
        };
        if !seen.insert(id.to_string()) {
            d.push(err("HIT-R002", format!("{path}/id"), msg!("diag.duplicate_id", id = id)));
        }
        let rtype = match r.get("type").and_then(Value::as_str).unwrap_or("work") {
            "work" => ResourceType::Work,
            "material" => ResourceType::Material,
            "cost" => ResourceType::Cost,
            o => {
                d.push(err("HIT-E030", format!("{path}/type"), msg!("diag.bad_resource_type", value = o)));
                continue;
            }
        };
        let calendar = r.get("calendar").and_then(Value::as_str).map(String::from);
        if let Some(c) = &calendar {
            if !calendars.contains_key(c) {
                d.push(err("HIT-R001", format!("{path}/calendar"), msg!("diag.missing_calendar", id = c)));
            }
        }
        let max_units = match r.get("maxUnits") {
            None => 1000,
            Some(v) => match milli(v).filter(|m| *m > 0) {
                Some(m) => m,
                None => {
                    d.push(err("HIT-E031", format!("{path}/maxUnits"), msg!("diag.max_units_positive")));
                    1000
                }
            },
        };
        let mut availability = Vec::new();
        for (j, x) in r.get("availability").and_then(Value::as_array).into_iter().flatten().enumerate() {
            let ap = format!("{path}/availability/{j}");
            let day = |k: &str| -> Result<Option<i64>, ()> {
                match x.get(k).and_then(Value::as_str) {
                    None => Ok(None),
                    Some(s) => start_instant(s).map(|t| Some(t.div_euclid(1440))).ok_or(()),
                }
            };
            match (day("from"), day("to"), x.get("units").map_or(Some(1000), milli)) {
                (Ok(a), Ok(b), Some(u)) if u >= 0 && a.zip(b).map_or(true, |(a, b)| a <= b) => availability.push((a, b, u)),
                _ => d.push(err("HIT-E031", ap, msg!("diag.bad_availability"))),
            }
        }
        let mut rates = Vec::new();
        for (j, x) in r.get("rates").and_then(Value::as_array).into_iter().flatten().enumerate() {
            let from = match x.get("from").and_then(Value::as_str) {
                None => i64::MIN,
                Some(s) => match start_instant(s) {
                    Some(t) => t,
                    None => {
                        d.push(err("HIT-E032", format!("{path}/rates/{j}/from"), msg!("diag.bad_date", value = s)));
                        continue;
                    }
                },
            };
            let c = |k: &str| x.get(k).and_then(cents).unwrap_or(0);
            rates.push(Rate { from, hour: c("hour"), overtime: c("overtime"), per_use: c("perUse"), per_unit: c("perUnit") });
        }
        rates.sort_by_key(|r| r.from);
        let accrue = Accrue::parse(r.get("accrue")).unwrap_or_else(|| {
            d.push(err("HIT-E030", format!("{path}/accrue"), msg!("diag.bad_accrue")));
            Accrue::Prorated
        });
        let kind = r.get("kind").and_then(Value::as_str).unwrap_or("internal");
        if !["internal", "external"].contains(&kind) {
            d.push(err("HIT-E030", format!("{path}/kind"), msg!("diag.bad_resource_kind", value = kind)));
        }
        out.push(Resource {
            id: id.to_string(),
            name: r.get("name").and_then(Value::as_str).unwrap_or(id).to_string(),
            rtype,
            external: kind == "external",
            calendar,
            max_units,
            availability,
            rates,
            accrue,
        });
    }
    out
}

pub fn parse_assignments(doc: &Value, items: &[Item], resources: &[Resource], d: &mut Vec<Diagnostic>) -> Vec<Assignment> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for (i, a) in doc.get("assignments").and_then(Value::as_array).into_iter().flatten().enumerate() {
        let path = format!("/assignments/{i}");
        let task = a.get("task").and_then(Value::as_str).unwrap_or("");
        let res = a.get("resource").and_then(Value::as_str).unwrap_or("");
        if !items.iter().any(|x| x.id == task) {
            d.push(err("HIT-R003", format!("{path}/task"), msg!("diag.missing_task", id = format!("{task:?}"))));
            continue;
        }
        let Some(r) = resources.iter().find(|x| x.id == res) else {
            d.push(err("HIT-R003", format!("{path}/resource"), msg!("diag.missing_resource", id = format!("{res:?}"))));
            continue;
        };
        if !seen.insert((task, res)) {
            d.push(err("HIT-R002", path.clone(), msg!("diag.already_assigned", resource = res, task = task)));
            continue;
        }
        let units = a.get("units").map_or(Some(1000), milli);
        let quantity = a.get("quantity").map_or(Some(0), milli);
        let amount = a.get("amount").map_or(Some(0), cents);
        let (Some(units), Some(quantity), Some(amount)) = (units, quantity, amount) else {
            d.push(err("HIT-E033", path, msg!("diag.bad_assignment_amount")));
            continue;
        };
        if r.rtype == ResourceType::Work && units <= 0 {
            d.push(err("HIT-E033", format!("{path}/units"), msg!("diag.units_positive")));
            continue;
        }
        // Hours of work: overtime and actual work (work resources only).
        let hours = |k: &str| -> Result<Option<i64>, ()> {
            match a.get(k) {
                None => Ok(None),
                Some(v) => v.as_f64().filter(|h| h.is_finite() && *h >= 0.0).map(|h| Some((h * 60.0).round() as i64)).ok_or(()),
            }
        };
        let (overtime, actual_work) = match (hours("overtimeWork"), hours("actualWork")) {
            (Ok(o), Ok(w)) => (o.unwrap_or(0), w),
            (o, _) => {
                let k = if o.is_err() { "overtimeWork" } else { "actualWork" };
                d.push(err("HIT-E033", format!("{path}/{k}"), msg!("diag.bad_hours", field = k)));
                continue;
            }
        };
        out.push(Assignment { task: task.into(), resource: res.into(), units, quantity, amount, overtime, actual_work });
    }
    out
}

/// Effective calendar of each task with work resources that have their own calendar. As in MS Project:
/// with a task calendar, the intersection with its resources'; without one, its resources'.
pub fn effective_calendars(
    items: &mut [Item],
    explicit: &BTreeSet<String>,
    assignments: &[Assignment],
    resources: &[Resource],
    calendars: &mut BTreeMap<String, Calendar>,
    start: i64,
    d: &mut Vec<Diagnostic>,
) {
    for it in items.iter_mut() {
        if it.kind == Kind::Summary || !it.use_resource_calendars {
            continue;
        }
        let res_cals: Vec<String> = assignments
            .iter()
            .filter(|a| a.task == it.id)
            .filter_map(|a| resources.iter().find(|r| r.id == a.resource))
            .filter(|r| r.rtype == ResourceType::Work)
            .filter_map(|r| r.calendar.clone())
            .filter(|c| calendars.contains_key(c))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        if res_cals.is_empty() {
            continue;
        }
        let mut parts: Vec<String> = res_cals;
        let base = if explicit.contains(&it.id) { it.calendar.clone() } else { parts.remove(0) };
        let key = std::iter::once(base.clone()).chain(parts.iter().cloned()).collect::<Vec<_>>().join("&");
        if key == it.calendar {
            continue;
        }
        if !calendars.contains_key(&key) {
            let others = parts.iter().map(|c| calendars[c].clone()).collect();
            let c = calendars[&base].intersected(others, key.clone());
            if !c.has_work_after(start) {
                d.push(err("HIT-E021", format!("/items/{}", it.id), msg!("diag.no_common_work", id = &it.id)));
                continue;
            }
            calendars.insert(key.clone(), c);
        }
        it.calendar = key;
    }
}

/// Rate in effect at an instant.
pub(crate) fn rate_at(r: &Resource, t: i64) -> Option<&Rate> {
    r.rates.iter().rev().find(|x| x.from <= t).or(r.rates.first())
}

/// Cost and work of an assignment, given its task's duration (minutes) and its start.
pub fn assignment_cost(a: &Assignment, r: &Resource, duration: i64, start: i64) -> (i64, i64) {
    let rate = rate_at(r, start);
    let (h, use_, unit) = rate.map_or((0, 0, 0), |x| (x.hour, x.per_use, x.per_unit));
    match r.rtype {
        ResourceType::Work => {
            let work = duration * a.units / 1000;
            (work, (work * h + 30) / 60 + use_)
        }
        ResourceType::Material => (0, (a.quantity * unit + 500) / 1000 + use_),
        ResourceType::Cost => (0, a.amount),
    }
}

/// Working minutes of each day between two instants, in a calendar (only days with work).
pub fn work_days(es: i64, ef: i64, cal: &Calendar) -> Vec<(i64, i64)> {
    let (d0, d1) = (es.div_euclid(MIN_PER_DAY), (ef - 1).div_euclid(MIN_PER_DAY));
    (d0..=d1.max(d0))
        .filter_map(|day| {
            let m = cal.work_between(es.max(day * MIN_PER_DAY), ef.min((day + 1) * MIN_PER_DAY));
            (m > 0).then_some((day, m))
        })
        .collect()
}

/// Daily load of each work resource and days on which it exceeds its capacity.
pub struct Load {
    pub work: i64,
    pub over_days: Vec<i64>,
    pub peak: i64,
}

pub fn loads<'c>(
    assignments: &[Assignment],
    resources: &[Resource],
    task_dates: &BTreeMap<String, (i64, i64)>,
    task_cal: &dyn Fn(&str) -> &'c Calendar,
    res_cal: &dyn Fn(&Resource) -> &'c Calendar,
) -> BTreeMap<String, Load> {
    let mut out = BTreeMap::new();
    for r in resources.iter().filter(|r| r.rtype == ResourceType::Work) {
        let mut day_load: BTreeMap<i64, i64> = BTreeMap::new();
        let mut work = 0;
        for a in assignments.iter().filter(|a| a.resource == r.id) {
            let Some(&(es, ef)) = task_dates.get(&a.task) else { continue };
            for (day, m) in work_days(es, ef, task_cal(&a.task)) {
                *day_load.entry(day).or_default() += m * a.units;
                work += m * a.units / 1000;
            }
        }
        let rc = res_cal(r);
        let mut over = Vec::new();
        let mut peak = 0;
        for (day, load) in &day_load {
            let dm = rc.day_minutes(*day);
            let cap = dm * r.units_on(*day);
            // Peak as a percentage of one full-time person (100 = 1.0).
            if dm > 0 {
                peak = peak.max(load * 100 / (dm * 1000));
            }
            if *load > cap {
                over.push(*day);
            }
        }
        out.insert(r.id.clone(), Load { work, over_days: over, peak });
    }
    out
}

pub fn day_text(day: i64) -> String {
    format_instant(day * MIN_PER_DAY)[..10].to_string()
}
