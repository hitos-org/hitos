// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Portfolio overview (§7.15): one row per plan of a program, with a traffic light and the reasons behind it.
//!
//! Read-only: the plans are calculated in memory and never written. The host program reads the files (and the
//! plans they reference) and passes them in; the core has no clock, so "today" comes from the caller too.

use crate::calendar::{format_instant, MIN_PER_DAY};
use crate::i18n::{join_list, Lang, Msg};
use crate::model::{outline_order, parse_plan, Kind};
use crate::msg;
use crate::schedule::{schedule, Options};
use crate::week::{day_text, done};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Thresholds of the traffic light, from `project.portfolio` of the program document.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PortfolioOptions {
    /// Finish slip against the baseline, in working days, from which a plan is red.
    pub red_slip_days: f64,
    /// Cost over the baseline cost, in percent, from which a plan is red.
    pub red_cost_pct: f64,
    /// A status date older than this many days marks the plan as not updated.
    pub stale_days: i64,
}

impl Default for PortfolioOptions {
    fn default() -> Self {
        PortfolioOptions { red_slip_days: 10.0, red_cost_pct: 10.0, stale_days: 14 }
    }
}

impl PortfolioOptions {
    pub fn from_json(v: &Value) -> PortfolioOptions {
        let d = PortfolioOptions::default();
        let num = |k: &str| v[k].as_f64().filter(|x| x.is_finite() && *x >= 0.0);
        PortfolioOptions {
            red_slip_days: num("redSlipDays").unwrap_or(d.red_slip_days),
            red_cost_pct: num("redCostPercent").unwrap_or(d.red_cost_pct),
            stale_days: num("staleDays").map_or(d.stale_days, |x| x as i64),
        }
    }
    fn to_json(self) -> Value {
        json!({"redSlipDays": self.red_slip_days, "redCostPercent": self.red_cost_pct, "staleDays": self.stale_days})
    }
}

/// One plan of the portfolio as the host program read it.
pub struct Member {
    /// Subproject id in the program.
    pub id: String,
    /// The plan, or `None` if its file could not be read.
    pub doc: Option<Value>,
    /// Plans it references (§5.5), by reference id; `None` for those that could not be read.
    pub refs: BTreeMap<String, Option<Value>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Light {
    Red,
    Amber,
    Unavailable,
    Green,
}

impl Light {
    fn as_str(self) -> &'static str {
        match self {
            Light::Red => "red",
            Light::Amber => "amber",
            Light::Unavailable => "unavailable",
            Light::Green => "green",
        }
    }
}

fn num1(x: f64) -> String {
    format!("{}", (x * 10.0).round() / 10.0)
}

fn reason(lang: Lang, level: Light, code: &str, m: Msg) -> (Light, Value) {
    (level, json!({"code": code, "level": level.as_str(), "message": m.render(lang)}))
}

/// The overview of a program's plans, worst first. `today` is a day number (days since 1970-01-01).
pub fn portfolio(program: &Value, members: &[Member], today: Option<i64>, lang: Lang) -> Value {
    let opt = PortfolioOptions::from_json(&program["project"]["portfolio"]);
    let subs: Vec<&Value> = program["subprojects"].as_array().into_iter().flatten().collect();
    let mut rows: Vec<(Light, f64, String, Value)> = vec![];
    for m in members {
        let entry = subs.iter().find(|s| s["id"] == m.id.as_str()).copied().unwrap_or(&Value::Null);
        let (light, slip, row) = member(entry, m, today, opt, lang);
        let name = row["name"].as_str().unwrap_or("").to_lowercase();
        rows.push((light, slip, name, row));
    }
    // Worst first; within a colour, the largest slip first, then by name.
    rows.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)));
    let count = |l: Light| rows.iter().filter(|r| r.0 == l).count();
    let finish = rows.iter().filter_map(|r| r.3["finish"].as_str()).max().map(String::from);
    json!({
        "options": opt.to_json(),
        "today": today.map(|d| format_instant(d * MIN_PER_DAY)),
        "summary": {"red": count(Light::Red), "amber": count(Light::Amber), "green": count(Light::Green),
                    "unavailable": count(Light::Unavailable), "finish": finish},
        "projects": rows.into_iter().map(|r| r.3).collect::<Vec<_>>(),
    })
}

fn member(entry: &Value, m: &Member, today: Option<i64>, opt: PortfolioOptions, lang: Lang) -> (Light, f64, Value) {
    let base = |name: &str| json!({"id": m.id, "source": entry["source"], "name": name});
    let Some(doc) = &m.doc else {
        // Not readable: the last known dates the program keeps, if any.
        let known = &entry["lastKnown"];
        let name = known["name"].as_str().or(entry["name"].as_str()).unwrap_or(&m.id);
        let mut row = base(name);
        let r = if known["finish"].is_string() {
            row["start"] = known["start"].clone();
            row["finish"] = known["finish"].clone();
            reason(lang, Light::Unavailable, "unavailable", msg!("portfolio.r.unavailable"))
        } else {
            reason(lang, Light::Unavailable, "unavailable", msg!("portfolio.r.unavailable_none"))
        };
        row["status"] = json!("unavailable");
        row["reasons"] = json!([r.1]);
        return (Light::Unavailable, 0.0, row);
    };
    let name = doc["project"]["name"].as_str().or(entry["name"].as_str()).unwrap_or(&m.id);
    let mut row = base(name);
    if let Some(o) = doc["project"]["owner"].as_str() {
        row["owner"] = json!(o);
    }
    let fail = |mut row: Value, list: Vec<String>| {
        let r = reason(lang, Light::Red, "errors", msg!("portfolio.r.errors", list = list.join("; ")));
        row["status"] = json!("red");
        row["reasons"] = json!([r.1]);
        (Light::Red, f64::MAX, row)
    };
    let errors = |d: &[crate::model::Diagnostic]| d.iter().filter(|x| x.is_error()).map(|x| format!("{} {}", x.code, x.message(lang))).collect::<Vec<_>>();
    let (calc, diags) = match crate::reference::schedule_with(doc, &m.refs, Options::default()) {
        Ok(x) => x,
        Err(d) => return fail(row, errors(&d)),
    };
    let calculable = crate::reference::calculable(doc);
    let (plan, d) = parse_plan(&calculable);
    let Some(plan) = plan else { return fail(row, errors(&d)) };
    let s = match schedule(plan, Options::default()) {
        Ok(s) => s,
        Err(d) => return fail(row, errors(&d)),
    };
    let c = &calc["computed"];
    for k in ["finish", "baselineFinish", "finishVarianceDays", "cost", "baselineCost", "costVariance", "currency", "spi", "cpi", "eac"] {
        if !c[k].is_null() {
            row[k] = c[k].clone();
        }
    }
    let plan = &s.plan;
    row["start"] = json!(format_instant(plan.start));
    let names: BTreeMap<&str, &str> = doc["items"].as_array().into_iter().flatten().filter_map(|i| Some((i["id"].as_str()?, i["name"].as_str().unwrap_or("")))).collect();
    let name_of = |id: &str| names.get(id).copied().filter(|n| !n.trim().is_empty()).unwrap_or(id).to_string();
    let own: Vec<_> = plan.items.iter().filter(|i| !i.external).collect();

    // Progress: own tasks weighted by duration; finished ones count as 100 %.
    let (mut w, mut wp) = (0i64, 0i64);
    for it in own.iter().filter(|i| i.kind == Kind::Task) {
        w += it.duration;
        wp += it.duration * if done(it) { 100 } else { it.percent.clamp(0, 100) };
    }
    if w > 0 {
        row["percentComplete"] = json!((wp as f64 / w as f64).round() as i64);
    }

    // Next milestone: the first own unfinished one by computed finish, ties in outline order.
    let order: BTreeMap<&str, usize> = outline_order(doc).into_iter().enumerate().map(|(n, id)| (id, n)).collect();
    if let Some(ms) = own
        .iter()
        .filter(|i| i.kind == Kind::Milestone && !done(i))
        .filter_map(|i| Some((s.nodes.get(&i.id)?.ef, order.get(i.id.as_str()).copied().unwrap_or(usize::MAX), *i)))
        .min_by_key(|x| (x.0, x.1))
    {
        let mut v = json!({"id": ms.2.id, "name": name_of(&ms.2.id), "finish": format_instant(ms.0)});
        if let Some(x) = c["items"][&ms.2.id]["finishVarianceDays"].as_f64() {
            v["finishVarianceDays"] = json!(x);
        }
        row["nextMilestone"] = v;
    }

    let mut reasons: Vec<(Light, Value)> = vec![];
    let slip = c["finishVarianceDays"].as_f64();
    match slip {
        Some(x) if x >= opt.red_slip_days && x > 0.0 => reasons.push(reason(lang, Light::Red, "slip", msg!("portfolio.r.slip", days = num1(x)))),
        Some(x) if x > 0.0 => reasons.push(reason(lang, Light::Amber, "slip", msg!("portfolio.r.slip", days = num1(x)))),
        Some(_) => {}
        None => reasons.push(reason(lang, Light::Amber, "noBaseline", msg!("portfolio.r.no_baseline"))),
    }
    if let (Some(cv), Some(bc)) = (c["costVariance"].as_f64(), c["baselineCost"].as_f64()) {
        if cv > 0.0 && bc > 0.0 {
            let pct = cv / bc * 100.0;
            let level = if pct >= opt.red_cost_pct { Light::Red } else { Light::Amber };
            reasons.push(reason(lang, level, "cost", msg!("portfolio.r.cost", pct = format!("{}", pct.round() as i64))));
        } else if cv > 0.0 {
            // Usually a baseline saved before costs were entered: the overrun cannot be measured.
            reasons.push(reason(lang, Light::Amber, "baselineNoCost", msg!("portfolio.r.baseline_no_cost")));
        }
    }
    // Deadlines that the computed finish misses (own unfinished items).
    let missed: Vec<String> = own
        .iter()
        .filter(|i| !done(i) && i.kind != Kind::Summary)
        .filter(|i| matches!((i.deadline, s.nodes.get(&i.id)), (Some(dl), Some(n)) if n.ef > dl))
        .map(|i| name_of(&i.id))
        .collect();
    if !missed.is_empty() {
        let shown: Vec<String> = missed.iter().take(3).cloned().collect();
        let mut list = join_list(lang, &shown);
        if missed.len() > 3 {
            list = format!("{list} (+{})", missed.len() - 3);
        }
        reasons.push(reason(lang, Light::Red, "deadline", msg!("portfolio.r.deadline", list = list)));
    }
    // Late tasks, with the weekly view's rules (§7.14): needs a status date or today.
    if plan.status_date.is_some() || today.is_some() {
        if let Ok(wk) = crate::week::week(doc, &s, today, 1, lang) {
            let late: Vec<Value> = wk["items"].as_array().into_iter().flatten().filter(|i| i["status"] == "late").map(|i| json!({"id": i["id"], "name": i["name"], "note": i["note"]})).collect();
            if !late.is_empty() {
                reasons.push(reason(lang, Light::Amber, "late", msg!("portfolio.r.late", n = late.len())));
            }
            row["lateTasks"] = json!(late.len());
            row["late"] = json!(late);
        }
    }
    // Dependencies on other plans at risk (§5.5).
    let risks: Vec<Value> = diags
        .iter()
        .filter(|d| matches!(d.code, "HIT-M023" | "HIT-M024" | "HIT-M001" | "HIT-M011"))
        .map(|d| json!({"code": d.code, "message": d.message(lang)}))
        .collect();
    if !risks.is_empty() {
        reasons.push(reason(lang, Light::Amber, "dependencies", msg!("portfolio.r.dependencies", n = risks.len())));
    }
    row["dependencyRisks"] = json!(risks);
    // Is the plan kept up to date? Only once it has started.
    match (plan.status_date, today) {
        (Some(sd), Some(t)) => {
            let age = t - sd.div_euclid(MIN_PER_DAY);
            row["statusDate"] = json!(format_instant(sd));
            row["statusAgeDays"] = json!(age);
            if age > opt.stale_days {
                reasons.push(reason(lang, Light::Amber, "stale", msg!("portfolio.r.stale", days = age, date = day_text(lang, sd, false))));
            }
        }
        (Some(sd), None) => row["statusDate"] = json!(format_instant(sd)),
        (None, Some(t)) if t * MIN_PER_DAY >= plan.start => reasons.push(reason(lang, Light::Amber, "noStatus", msg!("portfolio.r.no_status"))),
        _ => {}
    }

    reasons.sort_by_key(|r| r.0);
    let light = reasons.first().map_or(Light::Green, |r| r.0);
    row["status"] = json!(light.as_str());
    let mut list: Vec<Value> = reasons.into_iter().map(|r| r.1).collect();
    if list.is_empty() {
        list.push(reason(lang, Light::Green, "onTrack", msg!("portfolio.r.on_track")).1);
    }
    row["reasons"] = json!(list);
    (light, slip.unwrap_or(0.0), row)
}
