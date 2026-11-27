// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Resource usage over time (§7.9): the daily load of each work resource, summed by
//! periods (days, Monday-to-Sunday weeks, months or a single period), as a percentage of one
//! full-time person according to the resource's calendar. It is what the resource view draws: the viewer
//! does not compute loads.

use crate::calendar::{civil_from_days, days_from_civil, format_instant, weekday, MIN_PER_DAY};
use crate::model::Kind;
use crate::resources::{work_days, ResourceType};
use crate::schedule::Schedule;
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Day,
    Week,
    Month,
    /// The whole range as a single period.
    All,
}

impl Step {
    pub fn parse(s: &str) -> Option<Step> {
        match s {
            "day" => Some(Step::Day),
            "week" => Some(Step::Week),
            "month" => Some(Step::Month),
            "all" => Some(Step::All),
            _ => None,
        }
    }
}

/// Periods `[first day, last day]` covering the range, clipped to its ends.
pub fn periods(from: i64, to: i64, step: Step) -> Vec<(i64, i64)> {
    let mut out = vec![];
    let mut d = from;
    while d <= to {
        let end = match step {
            Step::Day => d,
            Step::Week => d + (7 - weekday(d)),
            Step::Month => {
                let (y, m, _) = civil_from_days(d);
                let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
                days_from_civil(ny, nm, 1) - 1
            }
            Step::All => to,
        }
        .min(to);
        out.push((d, end));
        d = end + 1;
    }
    out
}

/// Rounded percentage (halves up) of `load` (thousandths × minutes) over `minutes` of working day.
fn pct(load: i64, minutes: i64) -> i64 {
    if minutes <= 0 {
        return 0;
    }
    (load * 100 + minutes * 500) / (minutes * 1000)
}

/// Usage of each work resource between two days (inclusive). `exclude`: tasks that do not count (to
/// know how busy someone is outside them). Per period: `pct` (average load), `peak` (the
/// busiest day), `cap` (average capacity), `over` (some day above its capacity) and `off` (the
/// resource does not work the whole period). Per task: its share of the load in each period.
pub fn usage(s: &Schedule, from: i64, to: i64, step: Step, exclude: &[&str]) -> Value {
    let plan = &s.plan;
    let ps = periods(from, to, step);
    let idx: BTreeMap<&str, &crate::model::Item> = plan.items.iter().map(|i| (i.id.as_str(), i)).collect();
    let mut resources = vec![];
    for r in plan.resources.iter().filter(|r| r.rtype == ResourceType::Work) {
        let rc = &plan.calendars[r.calendar.as_ref().unwrap_or(&plan.calendar)];
        // Load of each task per day within the range.
        let mut by_task: Vec<(String, i64, BTreeMap<i64, i64>)> = vec![];
        let mut total: BTreeMap<i64, i64> = BTreeMap::new();
        for a in plan.assignments.iter().filter(|a| a.resource == r.id && !exclude.contains(&a.task.as_str())) {
            let Some(it) = idx.get(a.task.as_str()) else { continue };
            let Some((es, ef)) = s.dates(&a.task) else { continue };
            if it.kind == Kind::Milestone {
                continue;
            }
            let days: BTreeMap<i64, i64> = work_days(es, ef, &plan.calendars[&it.calendar])
                .into_iter()
                .filter(|(d, _)| (from..=to).contains(d))
                .map(|(d, m)| (d, m * a.units))
                .collect();
            if days.is_empty() {
                continue;
            }
            for (d, l) in &days {
                *total.entry(*d).or_default() += l;
            }
            by_task.push((a.task.clone(), a.units, days));
        }
        let mut cells = vec![];
        let mut minutes = vec![];
        for &(a, b) in &ps {
            let (mut dm, mut cap, mut load, mut peak, mut over) = (0, 0, 0, 0, false);
            for d in a..=b {
                let m = rc.day_minutes(d);
                let l = total.get(&d).copied().unwrap_or(0);
                dm += m;
                cap += m * r.units_on(d);
                load += l;
                peak = peak.max(pct(l, m));
                over |= l > m * r.units_on(d);
            }
            minutes.push(dm);
            cells.push(json!({"pct": pct(load, dm), "peak": peak, "cap": pct(cap, dm), "over": over, "off": dm == 0}));
        }
        let tasks: Vec<Value> = by_task
            .iter()
            .map(|(t, units, days)| {
                let c: Vec<i64> = ps.iter().zip(&minutes).map(|(&(a, b), &dm)| pct(days.range(a..=b).map(|x| x.1).sum(), dm)).collect();
                json!({"task": t, "units": (*units * 100 + 500) / 1000, "cells": c})
            })
            .collect();
        resources.push(json!({"id": r.id, "capacity": (r.max_units * 100 + 500) / 1000, "cells": cells, "tasks": tasks}));
    }
    let day = |d: i64| format_instant(d * MIN_PER_DAY)[..10].to_string();
    json!({
        "periods": ps.iter().map(|&(a, b)| json!({"start": day(a), "end": day(b)})).collect::<Vec<_>>(),
        "resources": resources,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::parse_plan;
    use crate::schedule::{schedule, Options};

    fn day(s: &str) -> i64 {
        crate::calendar::parse_instant(s).unwrap().0.div_euclid(MIN_PER_DAY)
    }

    #[test]
    fn periodos_de_semana_y_mes() {
        // Wed 6 January 2027 to Tue 2 February.
        let w = periods(day("2027-01-06"), day("2027-02-02"), Step::Week);
        assert_eq!(w[0], (day("2027-01-06"), day("2027-01-10")));
        assert_eq!(w[1], (day("2027-01-11"), day("2027-01-17")));
        assert_eq!(*w.last().unwrap(), (day("2027-02-01"), day("2027-02-02")));
        let m = periods(day("2027-01-06"), day("2027-02-02"), Step::Month);
        assert_eq!(m, vec![(day("2027-01-06"), day("2027-01-31")), (day("2027-02-01"), day("2027-02-02"))]);
    }

    #[test]
    fn uso_por_semana_con_supervisor_en_la_fase() {
        // The recurso-en-fase conformance case: sup at 20 % on F (Mon 4 to Fri 8) and at 100 % on B (Wed 6 to Fri 8).
        let doc: Value = serde_json::from_str(include_str!("../../../conformance/recurso-en-fase.json")).unwrap();
        let (plan, _) = parse_plan(&doc["input"]);
        let s = schedule(plan.unwrap(), Options::default()).unwrap();
        let u = usage(&s, day("2027-01-04"), day("2027-01-10"), Step::Week, &[]);
        let c = &u["resources"][0]["cells"][0];
        // (2 × 20 % + 3 × 120 %) / 5 days = 80 %; the busiest day 120 %, above its 100 %.
        assert_eq!(c["pct"], 80);
        assert_eq!(c["peak"], 120);
        assert_eq!(c["cap"], 100);
        assert_eq!(c["over"], true);
        let t = &u["resources"][0]["tasks"];
        assert_eq!(t[0]["task"], "F");
        assert_eq!(t[0]["cells"][0], 20);
        assert_eq!(t[1]["task"], "B");
        assert_eq!(t[1]["cells"][0], 60);
        // Per day, and without counting B: what remains busy outside it.
        let d = usage(&s, day("2027-01-06"), day("2027-01-06"), Step::All, &["B"]);
        assert_eq!(d["resources"][0]["cells"][0]["pct"], 20);
        assert_eq!(d["resources"][0]["cells"][0]["over"], false);
        // It does not work on the weekend.
        let w = usage(&s, day("2027-01-09"), day("2027-01-10"), Step::All, &[]);
        assert_eq!(w["resources"][0]["cells"][0]["off"], true);
    }
}
