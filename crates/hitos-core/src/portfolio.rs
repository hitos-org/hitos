// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Portfolio overview (§7.15): one row per plan of a program, with a traffic light and the reasons behind it.
//!
//! Read-only: the plans are calculated in memory and never written. The host program reads the files (and the
//! plans they reference) and passes them in; the core has no clock, so "today" comes from the caller too.

use crate::calendar::{format_instant, parse_instant, weekday, MIN_PER_DAY};
use crate::i18n::{join_list, Lang, Msg};
use crate::model::{outline_order, parse_plan, Kind};
use crate::msg;
use crate::resources::money;
use crate::schedule::{schedule, Options, Schedule};
use crate::usage::{usage, Step};
use crate::week::{base64, day_text, done, header_name};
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
    /// Milestones due within this many days from today are listed.
    pub milestone_days: i64,
}

impl Default for PortfolioOptions {
    fn default() -> Self {
        PortfolioOptions { red_slip_days: 10.0, red_cost_pct: 10.0, stale_days: 14, milestone_days: 30 }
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
            milestone_days: num("milestoneDays").map_or(d.milestone_days, |x| x as i64),
        }
    }
    fn to_json(self) -> Value {
        json!({"redSlipDays": self.red_slip_days, "redCostPercent": self.red_cost_pct, "staleDays": self.stale_days, "milestoneDays": self.milestone_days})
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
    let mut milestones: Vec<(String, String, usize, Value)> = vec![];
    let mut people: BTreeMap<String, Person> = BTreeMap::new();
    for m in members {
        let entry = subs.iter().find(|s| s["id"] == m.id.as_str()).copied().unwrap_or(&Value::Null);
        let (light, slip, mut row, extra) = member(entry, m, today, opt, lang);
        if let Some(n) = entry["note"].as_str().filter(|n| !n.trim().is_empty()) {
            row["note"] = json!(n);
            if entry["noteDate"].is_string() {
                row["noteDate"] = entry["noteDate"].clone();
            }
        }
        let name = row["name"].as_str().unwrap_or("").to_string();
        for x in extra.milestones {
            milestones.push((x.0, name.to_lowercase(), x.1, x.2));
        }
        for (key, who, res, days) in extra.loads {
            let p = people.entry(key).or_insert_with(|| Person { name: who, plans: vec![] });
            p.plans.push((m.id.clone(), name.clone(), res, days));
        }
        rows.push((light, slip, name.to_lowercase(), row));
    }
    milestones.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    // Worst first; within a colour, the largest slip first, then by name.
    rows.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)));
    let count = |l: Light| rows.iter().filter(|r| r.0 == l).count();
    let finish = rows.iter().filter_map(|r| r.3["finish"].as_str()).max().map(String::from);
    let mut summary = json!({"red": count(Light::Red), "amber": count(Light::Amber), "green": count(Light::Green),
                             "unavailable": count(Light::Unavailable), "finish": finish,
                             "worse": rows.iter().filter(|r| r.3["change"]["trend"] == "worse").count()});
    totals(&mut summary, rows.iter().map(|r| &r.3));
    json!({
        "options": opt.to_json(),
        "today": today.map(|d| format_instant(d * MIN_PER_DAY)),
        "summary": summary,
        "projects": rows.into_iter().map(|r| r.3).collect::<Vec<_>>(),
        "milestones": milestones.into_iter().map(|m| m.3).collect::<Vec<_>>(),
        "overloads": overloads(people),
    })
}

/// Cents of a money figure.
fn cents(v: &Value) -> Option<i64> {
    v.as_f64().map(|x| (x * 100.0).round() as i64)
}

/// Budget (baseline cost), cost and variance of all readable plans, when they share one currency.
fn totals<'a>(summary: &mut Value, rows: impl Iterator<Item = &'a Value>) {
    let with_cost: Vec<&Value> = rows.filter(|r| r["cost"].is_number()).collect();
    if with_cost.is_empty() {
        return;
    }
    let currencies: std::collections::BTreeSet<&str> = with_cost.iter().filter_map(|r| r["currency"].as_str()).collect();
    if currencies.len() > 1 || (currencies.len() == 1 && with_cost.iter().any(|r| r["currency"].is_null())) {
        summary["mixedCurrencies"] = json!(true);
        return;
    }
    let sum = |k: &str| with_cost.iter().filter_map(|r| cents(&r[k])).sum::<i64>();
    summary["cost"] = money(sum("cost"));
    if with_cost.iter().any(|r| r["baselineCost"].is_number()) {
        summary["budget"] = money(sum("baselineCost"));
        summary["costVariance"] = money(sum("costVariance"));
    }
    if let Some(c) = currencies.first() {
        summary["currency"] = json!(c);
    }
}

/// A person who works in several plans, with their daily load in each: (plan id, plan name, resource id, day → (load %, capacity %)).
struct Person {
    name: String,
    plans: Vec<(String, String, String, BTreeMap<i64, (i64, i64)>)>,
}

/// Days on which a person's load in two or more plans adds up to more than their capacity.
fn overloads(people: BTreeMap<String, Person>) -> Vec<Value> {
    let mut out: Vec<(i64, String, Value)> = vec![];
    for p in people.values().filter(|p| p.plans.len() >= 2) {
        let days: std::collections::BTreeSet<i64> = p.plans.iter().flat_map(|x| x.3.keys().copied()).collect();
        let (mut first, mut last, mut n, mut peak, mut cap_min) = (None, 0, 0, 0, i64::MAX);
        let mut involved: std::collections::BTreeSet<usize> = Default::default();
        for d in days {
            let busy: Vec<(usize, (i64, i64))> = p.plans.iter().enumerate().filter_map(|(i, x)| x.3.get(&d).map(|v| (i, *v))).collect();
            if busy.len() < 2 {
                continue;
            }
            let total: i64 = busy.iter().map(|b| b.1 .0).sum();
            let cap = busy.iter().map(|b| b.1 .1).min().unwrap_or(0);
            if total <= cap {
                continue;
            }
            first.get_or_insert(d);
            last = d;
            n += 1;
            peak = peak.max(total);
            cap_min = cap_min.min(cap);
            involved.extend(busy.iter().map(|b| b.0));
        }
        let Some(first) = first else { continue };
        let day = |d: i64| format_instant(d * MIN_PER_DAY)[..10].to_string();
        let mut plans: Vec<Value> = involved.iter().map(|&i| json!({"id": p.plans[i].0, "name": p.plans[i].1, "resource": p.plans[i].2})).collect();
        plans.sort_by(|a, b| a["name"].as_str().unwrap_or("").to_lowercase().cmp(&b["name"].as_str().unwrap_or("").to_lowercase()));
        out.push((first, p.name.to_lowercase(), json!({"person": p.name, "from": day(first), "to": day(last), "days": n, "peak": peak, "capacity": cap_min, "plans": plans})));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    out.into_iter().map(|x| x.2).collect()
}

/// Who a resource is across plans: their e-mail if they have one, otherwise their name, ignoring case and spaces.
fn person_key(r: &Value) -> Option<String> {
    let norm = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    if let Some(m) = r["email"].as_str().filter(|m| m.contains('@')) {
        return Some(norm(m));
    }
    r["name"].as_str().map(norm).filter(|n| !n.is_empty())
}

/// What a plan adds to the portfolio beyond its row.
#[derive(Default)]
struct Extra {
    /// Milestones due soon: (finish, outline position, entry).
    milestones: Vec<(String, usize, Value)>,
    /// Daily load of each work resource from today: (person key, name, resource id, day → (load %, capacity %)).
    loads: Vec<(String, String, String, BTreeMap<i64, (i64, i64)>)>,
}

/// Own unfinished milestones due by `today + days` (also overdue ones), with their state and who answers for them.
#[allow(clippy::too_many_arguments)]
fn soon(doc: &Value, s: &Schedule, calc: &Value, pid: &str, pname: &str, order: &BTreeMap<&str, usize>, today: i64, opt: PortfolioOptions) -> Vec<(String, usize, Value)> {
    let raw: BTreeMap<&str, &Value> = doc["items"].as_array().into_iter().flatten().filter_map(|i| Some((i["id"].as_str()?, i))).collect();
    let res: BTreeMap<&str, &str> = doc["resources"].as_array().into_iter().flatten().filter_map(|r| Some((r["id"].as_str()?, r["name"].as_str().unwrap_or("")))).collect();
    let idx: BTreeMap<&str, &crate::model::Item> = s.plan.items.iter().map(|i| (i.id.as_str(), i)).collect();
    let responsible = |id: &str| -> Option<String> {
        let mut cur = Some(id);
        while let Some(x) = cur {
            if let Some(r) = raw.get(x).and_then(|v| v["responsible"].as_str()) {
                return Some(res.get(r).copied().filter(|n| !n.is_empty()).unwrap_or(r).to_string());
            }
            cur = idx.get(x).and_then(|i| i.parent.as_deref());
        }
        None
    };
    let mut out = vec![];
    for it in s.plan.items.iter().filter(|i| !i.external && i.kind == Kind::Milestone && !done(i)) {
        let Some(n) = s.nodes.get(&it.id) else { continue };
        let day = n.ef.div_euclid(MIN_PER_DAY);
        if day > today + opt.milestone_days {
            continue;
        }
        let c = &calc["computed"]["items"][&it.id];
        let var = c["finishVarianceDays"].as_f64();
        let missed = it.deadline.is_some_and(|dl| n.ef > dl);
        let status = if missed || var.is_some_and(|v| v >= opt.red_slip_days && v > 0.0) {
            "red"
        } else if var.is_some_and(|v| v > 0.0) || day < today {
            "amber"
        } else {
            "green"
        };
        let name = raw.get(it.id.as_str()).and_then(|v| v["name"].as_str()).filter(|n| !n.trim().is_empty()).unwrap_or(&it.id);
        let mut v = json!({"project": pid, "projectName": pname, "id": it.id, "name": name, "finish": format_instant(n.ef), "status": status});
        for k in ["baselineFinish", "finishVarianceDays"] {
            if !c[k].is_null() {
                v[k] = c[k].clone();
            }
        }
        if let Some(dl) = it.deadline {
            // As written in the plan: a date alone means the end of that day.
            v["deadline"] = raw.get(it.id.as_str()).map(|r| r["deadline"].clone()).filter(Value::is_string).unwrap_or_else(|| json!(format_instant(dl)));
            v["missesDeadline"] = json!(missed);
        }
        if let Some(r) = responsible(&it.id) {
            v["responsible"] = json!(r);
        }
        out.push((format_instant(n.ef), order.get(it.id.as_str()).copied().unwrap_or(usize::MAX), v));
    }
    out
}

/// Daily load and capacity (percent of a full day of the resource) of each work resource from today to the plan's finish.
fn loads(doc: &Value, s: &Schedule, today: i64) -> Vec<(String, String, String, BTreeMap<i64, (i64, i64)>)> {
    let last = (s.finish - 1).div_euclid(MIN_PER_DAY);
    if last < today {
        return vec![];
    }
    let u = usage(s, today, last, Step::Day, &[]);
    let raw: BTreeMap<&str, &Value> = doc["resources"].as_array().into_iter().flatten().filter_map(|r| Some((r["id"].as_str()?, r))).collect();
    let mut out = vec![];
    for r in u["resources"].as_array().into_iter().flatten() {
        let Some(id) = r["id"].as_str() else { continue };
        let Some(v) = raw.get(id) else { continue };
        let Some(key) = person_key(v) else { continue };
        let days: BTreeMap<i64, (i64, i64)> = r["cells"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .filter(|(_, c)| c["pct"].as_i64().unwrap_or(0) > 0)
            .map(|(i, c)| (today + i as i64, (c["pct"].as_i64().unwrap_or(0), c["cap"].as_i64().unwrap_or(0))))
            .collect();
        if !days.is_empty() {
            out.push((key, v["name"].as_str().unwrap_or(id).to_string(), id.to_string(), days));
        }
    }
    out
}

/// Change since last week: against the newest entry of the subproject's `history` dated before this week's Monday.
fn change(entry: &Value, row: &Value, light: Light, s: &Schedule, today: i64) -> Option<Value> {
    let monday = today - (weekday(today) - 1);
    let day = |v: &Value| v["date"].as_str().and_then(parse_instant).map(|x| x.0.div_euclid(MIN_PER_DAY));
    let prev = entry["history"].as_array()?.iter().filter(|h| day(h).is_some_and(|d| d < monday)).max_by_key(|h| day(h))?;
    let rank = |st: &str| match st {
        "red" => 0,
        "amber" => 1,
        "unavailable" => 2,
        _ => 3,
    };
    let mut v = json!({"since": prev["date"]});
    let old = prev["status"].as_str().unwrap_or("");
    if !old.is_empty() && old != light.as_str() {
        v["status"] = json!(old);
    }
    let mut moved = 0.0;
    if let (Some(a), Some(b)) = (prev["finish"].as_str().and_then(parse_instant), row["finish"].as_str().and_then(parse_instant)) {
        let cal = &s.plan.calendars[&s.plan.calendar];
        moved = cal.work_between(a.0, b.0) as f64 / cal.minutes_per_day.max(1) as f64;
        v["finishDays"] = json!(moved);
    }
    let mut cost = 0;
    if let (Some(a), Some(b)) = (cents(&prev["cost"]), cents(&row["cost"])) {
        cost = b - a;
        v["cost"] = money(cost);
    }
    let (r0, r1) = (rank(old), rank(light.as_str()));
    let trend = if !old.is_empty() && r1 != r0 {
        if r1 < r0 { "worse" } else { "better" }
    } else if moved != 0.0 {
        if moved > 0.0 { "worse" } else { "better" }
    } else if cost != 0 {
        if cost > 0 { "worse" } else { "better" }
    } else {
        "same"
    };
    v["trend"] = json!(trend);
    Some(v)
}

fn member(entry: &Value, m: &Member, today: Option<i64>, opt: PortfolioOptions, lang: Lang) -> (Light, f64, Value, Extra) {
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
        return (Light::Unavailable, 0.0, row, Extra::default());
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
        (Light::Red, f64::MAX, row, Extra::default())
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
    let mut extra = Extra::default();
    if let Some(t) = today {
        if let Some(c) = change(entry, &row, light, &s, t) {
            row["change"] = c;
        }
        extra.milestones = soon(doc, &s, &calc, &m.id, name, &order, t, opt);
        extra.loads = loads(doc, &s, t);
    }
    (light, slip.unwrap_or(0.0), row, extra)
}

fn t(lang: Lang, key: &'static str) -> String {
    Msg::new(key).render(lang)
}

/// An amount without decimals, with the language's thousands separator, and its currency.
fn amount(lang: Lang, x: f64, currency: Option<&str>, signed: bool) -> String {
    let n = x.round() as i64;
    let digits = n.unsigned_abs().to_string();
    let sep = if matches!(lang, Lang::En | Lang::EnUs) { ',' } else { '.' };
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(sep);
        }
        out.push(c);
    }
    let sign = if n < 0 { "-" } else if signed && n > 0 { "+" } else { "" };
    match currency {
        Some(c) => format!("{sign}{out} {c}"),
        None => format!("{sign}{out}"),
    }
}

fn signed_days(x: f64) -> String {
    let v = (x * 10.0).round() / 10.0;
    if v > 0.0 { format!("+{v}") } else { format!("{v}") }
}

fn date_of(lang: Lang, v: &Value, finish: bool) -> String {
    v.as_str().and_then(parse_instant).map(|x| day_text(lang, x.0, finish && x.1)).unwrap_or_default()
}

fn status_word(lang: Lang, st: &str) -> String {
    t(lang, match st {
        "red" => "portfolio.s.red",
        "amber" => "portfolio.s.amber",
        "green" => "portfolio.s.green",
        _ => "portfolio.s.unavailable",
    })
}

/// The overview as plain text: the summary, each plan with its reasons, milestones due soon and people overloaded
/// across plans. For the terminal and the body of the e-mail.
pub fn text(out: &Value, name: &str, lang: Lang) -> String {
    let s = &out["summary"];
    let mut lines = vec![];
    let today = date_of(lang, &out["today"], false);
    lines.push(
        msg!("portfolio.t.head", name = name, date = today.clone(), red = s["red"].clone(), amber = s["amber"].clone(), green = s["green"].clone()).render(lang),
    );
    if s["unavailable"].as_u64().unwrap_or(0) > 0 {
        lines.push(msg!("portfolio.t.unavailable", n = s["unavailable"].clone()).render(lang));
    }
    if s["worse"].as_u64().unwrap_or(0) > 0 {
        lines.push(msg!("portfolio.t.worse", n = s["worse"].clone()).render(lang));
    }
    let cur = s["currency"].as_str();
    if let (Some(c), Some(b)) = (s["cost"].as_f64(), s["budget"].as_f64()) {
        let var = s["costVariance"].as_f64().unwrap_or(c - b);
        lines.push(msg!("portfolio.t.totals", cost = amount(lang, c, cur, false), budget = amount(lang, b, cur, false), var = amount(lang, var, cur, true)).render(lang));
    }
    for p in out["projects"].as_array().into_iter().flatten() {
        lines.push(String::new());
        let st = p["status"].as_str().unwrap_or("");
        let mut head = format!("[{}] {}", status_word(lang, st), p["name"].as_str().unwrap_or(""));
        if p["finish"].is_string() {
            head.push_str(&format!(" — {} {}", t(lang, "portfolio.t.finish"), date_of(lang, &p["finish"], true)));
            if let Some(x) = p["finishVarianceDays"].as_f64().filter(|x| *x != 0.0) {
                head.push_str(&format!(" ({} {})", signed_days(x), t(lang, "portfolio.t.days")));
            }
        }
        if let Some(x) = p["percentComplete"].as_i64() {
            head.push_str(&format!(" · {x} %"));
        }
        lines.push(head);
        for r in p["reasons"].as_array().into_iter().flatten().filter(|r| r["code"] != "onTrack") {
            lines.push(format!("   - {}", r["message"].as_str().unwrap_or("")));
        }
        let c = &p["change"];
        if c.is_object() {
            let mut parts = vec![];
            if let Some(o) = c["status"].as_str() {
                parts.push(msg!("portfolio.t.was", status = status_word(lang, o).to_lowercase()).render(lang));
            }
            if let Some(x) = c["finishDays"].as_f64().filter(|x| *x != 0.0) {
                parts.push(msg!("portfolio.t.moved", days = signed_days(x)).render(lang));
            }
            if let Some(x) = c["cost"].as_f64().filter(|x| x.round() != 0.0) {
                parts.push(msg!("portfolio.t.cost_change", amount = amount(lang, x, p["currency"].as_str(), true)).render(lang));
            }
            if !parts.is_empty() {
                lines.push(format!("   {} {}", msg!("portfolio.t.since", date = date_of(lang, &c["since"], false)).render(lang), parts.join(", ")));
            }
        }
        if let Some(n) = p["note"].as_str() {
            lines.push(format!("   {}", msg!("portfolio.t.note", text = n.replace(['\r', '\n'], " ")).render(lang)));
        }
    }
    let ms = out["milestones"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    if !ms.is_empty() {
        lines.push(String::new());
        lines.push(msg!("portfolio.t.milestones", n = out["options"]["milestoneDays"].clone()).render(lang));
        for m in ms {
            let mut l = format!("   {}  {}: {}", date_of(lang, &m["finish"], true), m["projectName"].as_str().unwrap_or(""), m["name"].as_str().unwrap_or(""));
            if let Some(x) = m["finishVarianceDays"].as_f64().filter(|x| *x != 0.0) {
                l.push_str(&format!(" ({} {})", signed_days(x), t(lang, "portfolio.t.days")));
            }
            if m["missesDeadline"] == true {
                l.push_str(&format!(" {}", msg!("portfolio.t.misses", date = date_of(lang, &m["deadline"], true)).render(lang)));
            }
            if let Some(r) = m["responsible"].as_str() {
                l.push_str(&format!(" — {r}"));
            }
            lines.push(l);
        }
    }
    let ov = out["overloads"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    if !ov.is_empty() {
        lines.push(String::new());
        lines.push(t(lang, "portfolio.t.overloads"));
        for o in ov {
            let plans: Vec<String> = o["plans"].as_array().into_iter().flatten().filter_map(|p| p["name"].as_str().map(String::from)).collect();
            lines.push(format!(
                "   {}",
                msg!("portfolio.t.overload", person = o["person"].as_str().unwrap_or(""), days = o["days"].clone(), from = date_of(lang, &o["from"], false),
                     to = date_of(lang, &o["to"], false), peak = o["peak"].clone(), plans = join_list(lang, &plans))
                .render(lang)
            ));
        }
    }
    lines.join("\n")
}

/// An e-mail draft (`X-Unsent: 1`) for management: the overview as text and the HTML report attached.
/// Nothing is sent; the mail program opens it to review, add recipients and send.
pub fn eml(out: &Value, name: &str, report_html: &str, report_file: &str, lang: Lang) -> String {
    let today = date_of(lang, &out["today"], false);
    let subject = msg!("portfolio.t.subject", name = name, date = today).render(lang);
    let mut body = text(out, name, lang);
    body.push_str("\n\n");
    body.push_str(&t(lang, "portfolio.t.attached"));
    let boundary = "hitos-portfolio-report";
    let file = header_name(report_file);
    let mut o = String::new();
    o.push_str(&format!("Subject: =?UTF-8?B?{}?=\r\n", base64(subject.as_bytes())));
    o.push_str(&format!("MIME-Version: 1.0\r\nX-Unsent: 1\r\nContent-Type: multipart/mixed; boundary=\"{boundary}\"\r\n\r\n"));
    o.push_str(&format!("--{boundary}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: 8bit\r\n\r\n"));
    o.push_str(&body.replace('\n', "\r\n"));
    o.push_str("\r\n");
    o.push_str(&format!(
        "--{boundary}\r\nContent-Type: text/html; charset=utf-8; name=\"{file}\"\r\nContent-Disposition: attachment; filename=\"{file}\"\r\nContent-Transfer-Encoding: base64\r\n\r\n"
    ));
    let b = base64(report_html.as_bytes());
    for chunk in b.as_bytes().chunks(76) {
        o.push_str(std::str::from_utf8(chunk).unwrap_or(""));
        o.push_str("\r\n");
    }
    o.push_str(&format!("--{boundary}--\r\n"));
    o
}

/// The items of every plan with their calculated dates, for the portfolio's combined Gantt chart. Nothing is
/// calculated here that the plan's own calculation does not give: dates, baseline, critical, progress.
/// One entry per member, in the order given: `{id, name, start?, finish?, baselineFinish?, items}` or, for a plan
/// that cannot be read or calculated, `{id, name, unavailable: true}`.
pub fn gantt(program: &Value, members: &[Member]) -> Value {
    let subs: Vec<&Value> = program["subprojects"].as_array().into_iter().flatten().collect();
    let mut out = vec![];
    for m in members {
        let entry = subs.iter().find(|s| s["id"] == m.id.as_str()).copied().unwrap_or(&Value::Null);
        let fallback = entry["lastKnown"]["name"].as_str().or(entry["name"].as_str()).unwrap_or(&m.id).to_string();
        let calc = m.doc.as_ref().and_then(|d| crate::reference::schedule_with(d, &m.refs, Options::default()).ok().map(|c| (d, c.0)));
        let Some((doc, calc)) = calc else {
            out.push(json!({"id": m.id, "name": fallback, "unavailable": true}));
            continue;
        };
        let c = &calc["computed"];
        let raw: BTreeMap<&str, &Value> = doc["items"].as_array().into_iter().flatten().filter_map(|i| Some((i["id"].as_str()?, i))).collect();
        let level = |id: &str| {
            let (mut n, mut cur) = (0, raw.get(id).and_then(|i| i["parent"].as_str()));
            while let Some(p) = cur.filter(|_| n < 100) {
                n += 1;
                cur = raw.get(p).and_then(|i| i["parent"].as_str());
            }
            n
        };
        let mut items = vec![];
        let mut start: Option<String> = None;
        for id in outline_order(doc) {
            let (Some(it), ci) = (raw.get(id), &c["items"][id]) else { continue };
            let (Some(s0), Some(f0)) = (ci["start"].as_str(), ci["finish"].as_str()) else { continue };
            if start.as_deref().is_none_or(|x| s0 < x) {
                start = Some(s0.to_string());
            }
            let done = it["actualFinish"].is_string();
            let pct = if done { 100 } else { it["percentComplete"].as_i64().unwrap_or(0).clamp(0, 100) };
            let mut v = json!({"id": id, "name": it["name"].as_str().unwrap_or(id), "type": it["type"].as_str().unwrap_or("task"),
                               "level": level(id), "start": s0, "finish": f0, "critical": ci["critical"] == true, "percentComplete": pct});
            for k in ["baselineStart", "baselineFinish", "finishVarianceDays"] {
                if !ci[k].is_null() {
                    v[k] = ci[k].clone();
                }
            }
            if it["deadline"].is_string() {
                v["deadline"] = it["deadline"].clone();
            }
            items.push(v);
        }
        let name = doc["project"]["name"].as_str().unwrap_or(&fallback);
        let mut plan = json!({"id": m.id, "name": name, "items": items});
        if let Some(s0) = start {
            plan["start"] = json!(s0);
        }
        for k in ["finish", "baselineFinish"] {
            if !c[k].is_null() {
                plan[k] = c[k].clone();
            }
        }
        out.push(plan);
    }
    Value::Array(out)
}
