// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Export to MSPDI (MS Project XML), for those who keep working in MS Project.
//! Writes the inputs and the dates calculated by Hitos; MS Project recalculates them on opening the file.
//! Whatever has no equivalent (triggers, link strength, views) goes to the report.

use crate::calendar::{civil_from_days, format_instant, parse_duration, Calendar, MIN_PER_DAY};
use crate::model::{parse_plan, Diagnostic, Kind};
use crate::mspdi::{Level, Report};
use crate::resources::{cents, milli};
use crate::schedule::{schedule, Options, Schedule};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// Minimal indented XML writer. Element order follows the MSPDI schema,
/// because MS Project rejects files with elements out of order.
struct Xml {
    out: String,
    depth: usize,
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

impl Xml {
    fn open(&mut self, tag: &str) {
        let _ = writeln!(self.out, "{}<{tag}>", "  ".repeat(self.depth));
        self.depth += 1;
    }
    fn close(&mut self, tag: &str) {
        self.depth -= 1;
        let _ = writeln!(self.out, "{}</{tag}>", "  ".repeat(self.depth));
    }
    fn el(&mut self, tag: &str, v: impl std::fmt::Display) {
        let _ = writeln!(self.out, "{}<{tag}>{}</{tag}>", "  ".repeat(self.depth), esc(&v.to_string()));
    }
}

/// Instant → `2027-01-04T08:00:00`.
fn dt(t: i64) -> String {
    format!("{}:00", format_instant(t))
}

/// Minutes → `PT16H30M0S`.
fn dur(m: i64) -> String {
    let (s, a) = if m < 0 { ("-", -m) } else { ("", m) };
    format!("{s}PT{}H{}M0S", a / 60, a % 60)
}

fn clock(m: i64) -> String {
    if m >= 1440 { "00:00:00".into() } else { format!("{:02}:{:02}:00", m / 60, m % 60) }
}

/// Amount → cents, as MSPDI stores them.
fn money_cents(v: &Value) -> Option<i64> {
    cents(v).filter(|c| *c != 0)
}

fn amount(c: i64) -> String {
    // MSPDI stores amounts in cents, without decimals.
    c.to_string()
}

fn rate_text(c: i64) -> String {
    let (e, r) = (c / 100, (c % 100).abs());
    if r == 0 { e.to_string() } else { format!("{e}.{r:02}") }
}

fn working_times(x: &mut Xml, shifts: &[(i64, i64)]) {
    if shifts.is_empty() {
        return;
    }
    x.open("WorkingTimes");
    for (a, b) in shifts {
        x.open("WorkingTime");
        x.el("FromTime", clock(*a));
        x.el("ToTime", clock(*b));
        x.close("WorkingTime");
    }
    x.close("WorkingTimes");
}

/// A base calendar: week and exceptions (holidays and days with their own hours).
fn write_calendar(x: &mut Xml, uid: i64, name: &str, c: &Calendar, years: (i64, i64), report: &mut Report) {
    x.open("Calendar");
    x.el("UID", uid);
    x.el("Name", name);
    x.el("IsBaseCalendar", 1);
    x.el("IsBaselineCalendar", 0);
    x.el("BaseCalendarUID", -1);
    x.open("WeekDays");
    for day_type in 1..=7 {
        // MSPDI: 1 = Sunday … 7 = Saturday. Hitos: index 0 = Monday.
        let shifts = &c.week[((day_type + 5) % 7) as usize];
        x.open("WeekDay");
        x.el("DayType", day_type);
        x.el("DayWorking", i32::from(!shifts.is_empty()));
        working_times(x, shifts);
        x.close("WeekDay");
    }
    x.close("WeekDays");
    let mut days: BTreeMap<i64, Vec<(i64, i64)>> = BTreeMap::new();
    if !c.yearly.is_empty() {
        // MSPDI has yearly recurrence, but with encodings that vary between versions;
        // the concrete dates in the project's years are written.
        for y in years.0..=years.1 {
            for ((m, d), s) in &c.yearly {
                if let Some(day) = crate::calendar::parse_instant(&format!("{y:04}-{m:02}-{d:02}")).map(|t| t.0 / MIN_PER_DAY) {
                    days.insert(day, s.clone());
                }
            }
        }
        report.note("HIT-X305", Level::Approximated, "export.x305", format!("{name}: {}–{}", years.0, years.1));
    }
    for (d, s) in &c.days {
        days.insert(*d, s.clone());
    }
    if !days.is_empty() {
        x.open("Exceptions");
        let list: Vec<(i64, &Vec<(i64, i64)>)> = days.iter().map(|(d, s)| (*d, s)).collect();
        let mut i = 0;
        while i < list.len() {
            let (a, s) = list[i];
            let mut b = a;
            while i + 1 < list.len() && list[i + 1].0 == b + 1 && list[i + 1].1 == s {
                i += 1;
                b += 1;
            }
            i += 1;
            x.open("Exception");
            x.el("EnteredByOccurrences", 0);
            x.open("TimePeriod");
            x.el("FromDate", dt(a * MIN_PER_DAY));
            x.el("ToDate", dt(b * MIN_PER_DAY + 1439));
            x.close("TimePeriod");
            x.el("Occurrences", 1);
            x.el("Name", report.t(if s.is_empty() { "export.nonworking" } else { "export.special_hours" }));
            x.el("Type", 1);
            x.el("DayWorking", i32::from(!s.is_empty()));
            working_times(x, s);
            x.close("Exception");
        }
        x.close("Exceptions");
    }
    x.close("Calendar");
}

fn has_shape_uuid(s: &str) -> bool {
    s.len() == 36 && s.chars().enumerate().all(|(i, c)| if [8, 13, 18, 23].contains(&i) { c == '-' } else { c.is_ascii_hexdigit() })
}

/// Writes the plan as MSPDI. Calculates the plan to write the dates; a plan with errors is not exported.
/// MS Project accrual code: 1 start, 2 end, 3 prorated.
fn accrual(a: crate::resources::Accrue) -> i32 {
    match a {
        crate::resources::Accrue::Start => 1,
        crate::resources::Accrue::End => 2,
        crate::resources::Accrue::Prorated => 3,
    }
}

/// `lang` is the language of the report and of the written exception names.
pub fn export_mspdi(doc: &Value, lang: crate::i18n::Lang) -> Result<(String, Report), Vec<Diagnostic>> {
    // Microsoft Project knows nothing of cross-plan references (§5.5): only the own plan is exported.
    let own = crate::reference::own_only(doc);
    let doc: &Value = &own;
    let (plan, _) = parse_plan(doc);
    let Some(plan) = plan else {
        return Err(parse_plan(doc).1.into_iter().filter(Diagnostic::is_error).collect());
    };
    let s: Schedule = schedule(plan, Options::default())?;
    let plan = &s.plan;
    let mut report = Report::new(lang);
    let project = doc.get("project").cloned().unwrap_or(Value::Null);
    let pcal = &plan.calendars[&plan.calendar];
    let mpd = pcal.minutes_per_day.max(1);
    let years = (civil_from_days(plan.start.div_euclid(MIN_PER_DAY)).0, civil_from_days(s.finish.div_euclid(MIN_PER_DAY)).0 + 1);

    // Calendars: those in the document, plus the standard one if used without being defined.
    let doc_cals: Vec<&Value> = doc.get("calendars").and_then(Value::as_array).into_iter().flatten().collect();
    let mut cal_order: Vec<String> = doc_cals.iter().filter_map(|c| c["id"].as_str().map(String::from)).filter(|id| plan.calendars.contains_key(id)).collect();
    let mut referenced: BTreeSet<String> = BTreeSet::from([plan.calendar.clone()]);
    for it in doc.get("items").and_then(Value::as_array).into_iter().flatten() {
        if let Some(c) = it["calendar"].as_str() {
            referenced.insert(c.into());
        }
    }
    for r in &plan.resources {
        if let Some(c) = &r.calendar {
            referenced.insert(c.clone());
        }
    }
    for id in &referenced {
        if !cal_order.contains(id) && plan.calendars.contains_key(id) {
            cal_order.insert(0, id.clone());
        }
    }
    let cal_uid: BTreeMap<String, i64> = cal_order.iter().enumerate().map(|(i, id)| (id.clone(), i as i64 + 1)).collect();
    let cal_name = |id: &str| doc_cals.iter().find(|c| c["id"] == id).and_then(|c| c["name"].as_str()).unwrap_or(id).to_string();

    // Elements in schema order: each summary task followed by what it contains.
    let items: Vec<&Value> = doc.get("items").and_then(Value::as_array).into_iter().flatten().collect();
    let ids: BTreeSet<&str> = items.iter().filter_map(|i| i["id"].as_str()).collect();
    let mut order: Vec<(&Value, usize, String)> = vec![];
    fn walk<'a>(items: &[&'a Value], parent: Option<&str>, ids: &BTreeSet<&str>, level: usize, prefix: &str, out: &mut Vec<(&'a Value, usize, String)>) {
        let mut n = 0;
        for it in items {
            let p = it["parent"].as_str().filter(|p| ids.contains(p));
            if p != parent || level > 64 {
                continue;
            }
            n += 1;
            let wbs = if prefix.is_empty() { n.to_string() } else { format!("{prefix}.{n}") };
            out.push((it, level, wbs.clone()));
            if it["type"] == "summary" {
                walk(items, it["id"].as_str(), ids, level + 1, &wbs, out);
            }
        }
    }
    walk(&items, None, &ids, 1, "", &mut order);
    // UID: MS Project's if the plan came from there and it isn't repeated; otherwise the row.
    let msp_uids: Vec<Option<i64>> = order.iter().map(|(it, _, _)| it["extensions"]["msproject"]["uid"].as_i64().filter(|u| *u > 0)).collect();
    let unique: BTreeSet<i64> = msp_uids.iter().flatten().copied().collect();
    let keep = unique.len() == order.len();
    let uid_of: BTreeMap<&str, i64> = order
        .iter()
        .enumerate()
        .map(|(i, (it, _, _))| (it["id"].as_str().unwrap_or(""), if keep { msp_uids[i].unwrap() } else { i as i64 + 1 }))
        .collect();

    let resources: Vec<&Value> = doc.get("resources").and_then(Value::as_array).into_iter().flatten().collect();
    let res_uid: BTreeMap<&str, i64> = resources.iter().enumerate().filter_map(|(i, r)| Some((r["id"].as_str()?, i as i64 + 1))).collect();
    let item_of = |id: &str| plan.items.iter().find(|i| i.id == id);
    let item_mpd = |id: &str| {
        let explicit = items.iter().find(|i| i["id"] == id).and_then(|i| i["calendar"].as_str()).unwrap_or(&plan.calendar);
        plan.calendars.get(explicit).map_or(mpd, |c| c.minutes_per_day.max(1))
    };

    let mut x = Xml { out: String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n"), depth: 0 };
    x.out.push_str("<Project xmlns=\"http://schemas.microsoft.com/project\">\n");
    x.depth = 1;
    let name = project["name"].as_str().unwrap_or("Proyecto");
    x.el("SaveVersion", 14);
    x.el("Name", format!("{name}.xml"));
    if let Some(g) = project["id"].as_str().filter(|g| has_shape_uuid(g)) {
        x.el("GUID", g.to_uppercase());
    }
    x.el("Title", name);
    x.el("ScheduleFromStart", 1);
    x.el("StartDate", dt(pcal.next_work(plan.start)));
    x.el("FinishDate", dt(s.finish));
    if let Some(c) = &plan.currency {
        x.el("CurrencyCode", c);
    }
    x.el("CalendarUID", cal_uid[&plan.calendar]);
    let first_day = pcal.week.iter().find(|w| !w.is_empty()).cloned().unwrap_or_default();
    x.el("DefaultStartTime", clock(first_day.first().map_or(480, |s| s.0)));
    x.el("DefaultFinishTime", clock(first_day.last().map_or(1020, |s| s.1)));
    x.el("MinutesPerDay", mpd);
    x.el("MinutesPerWeek", pcal.week.iter().map(|d| d.iter().map(|(a, b)| b - a).sum::<i64>()).sum::<i64>().max(mpd));
    x.el("DaysPerMonth", 20);
    x.el("DefaultTaskType", 1);
    x.el("DurationFormat", 7);
    x.el("WorkFormat", 2);
    x.el("HonorConstraints", 1);
    x.el("NewTasksEffortDriven", 0);
    if let Some(sd) = plan.status_date {
        x.el("StatusDate", dt(sd));
    }
    x.el("NewTasksAreManual", 0);

    x.open("Calendars");
    for id in &cal_order {
        write_calendar(&mut x, cal_uid[id], &cal_name(id), &plan.calendars[id], years, &mut report);
    }
    // Each work resource has its calendar, derived from the base without changes.
    let mut next_cal = cal_order.len() as i64 + 1;
    let mut res_cal: BTreeMap<&str, i64> = BTreeMap::new();
    for r in &resources {
        let (Some(id), "work") = (r["id"].as_str(), r["type"].as_str().unwrap_or("work")) else { continue };
        let base = r["calendar"].as_str().and_then(|c| cal_uid.get(c)).copied().unwrap_or(cal_uid[&plan.calendar]);
        x.open("Calendar");
        x.el("UID", next_cal);
        x.el("Name", r["name"].as_str().unwrap_or(id));
        x.el("IsBaseCalendar", 0);
        x.el("IsBaselineCalendar", 0);
        x.el("BaseCalendarUID", base);
        x.close("Calendar");
        res_cal.insert(id, next_cal);
        next_cal += 1;
    }
    x.close("Calendars");
    report.count("calendars", cal_order.len());

    // Baselines: BL<n> → number n; the active one without a number, 0.
    let active = project["baseline"].as_str();
    let mut bl_number: BTreeMap<String, i64> = BTreeMap::new();
    let baselines: Vec<&Value> = doc.get("baselines").and_then(Value::as_array).into_iter().flatten().collect();
    for b in &baselines {
        let id = b["id"].as_str().unwrap_or("");
        if let Some(n) = id.strip_prefix("BL").and_then(|n| n.parse::<i64>().ok()).filter(|n| (0..=10).contains(n)) {
            bl_number.insert(id.into(), n);
        }
    }
    for b in &baselines {
        let id = b["id"].as_str().unwrap_or("");
        if bl_number.contains_key(id) {
            continue;
        }
        let used: BTreeSet<i64> = bl_number.values().copied().collect();
        let want = if Some(id) == active && !used.contains(&0) { Some(0) } else { (1..=10).find(|n| !used.contains(n)) };
        match want {
            Some(n) => {
                bl_number.insert(id.into(), n);
            }
            None => report.note("HIT-X306", Level::Lost, "export.x306", id.to_string()),
        }
    }
    report.count("baselines", bl_number.len());

    x.open("Tasks");
    x.open("Task");
    x.el("UID", 0);
    x.el("ID", 0);
    x.el("Name", name);
    x.el("Type", 1);
    x.el("IsNull", 0);
    x.el("WBS", 0);
    x.el("OutlineNumber", 0);
    x.el("OutlineLevel", 0);
    x.el("Start", dt(pcal.next_work(plan.start)));
    x.el("Finish", dt(s.finish));
    x.el("Duration", dur(pcal.work_between(pcal.next_work(plan.start), s.finish)));
    x.el("DurationFormat", 7);
    x.el("Milestone", 0);
    x.el("Summary", 1);
    x.close("Task");
    let critical: BTreeSet<&String> = s.critical.iter().collect();
    for (row, (it, level, wbs)) in order.iter().enumerate() {
        let id = it["id"].as_str().unwrap_or("");
        let Some(m) = item_of(id) else { continue };
        let (start, finish) = s.dates(id).unwrap_or((plan.start, plan.start));
        let explicit_cal = it["calendar"].as_str().and_then(|c| cal_uid.get(c));
        let cal = it["calendar"].as_str().and_then(|c| plan.calendars.get(c)).unwrap_or(pcal);
        x.open("Task");
        x.el("UID", uid_of[id]);
        x.el("ID", row + 1);
        x.el("Name", it["name"].as_str().unwrap_or(id));
        x.el("Active", 1);
        x.el("Manual", 0);
        x.el("Type", 1);
        x.el("IsNull", 0);
        x.el("WBS", wbs);
        x.el("OutlineNumber", wbs);
        x.el("OutlineLevel", level);
        x.el("Priority", 500);
        x.el("Start", dt(start));
        x.el("Finish", dt(finish));
        let minutes = match m.kind {
            Kind::Task => m.duration,
            Kind::Milestone => 0,
            Kind::Summary => cal.work_between(start, finish),
        };
        x.el("Duration", dur(minutes));
        x.el("DurationFormat", 7);
        x.el("EffortDriven", 0);
        x.el("Estimated", 0);
        x.el("Milestone", i32::from(m.kind == Kind::Milestone));
        x.el("Summary", i32::from(m.kind == Kind::Summary));
        x.el("Critical", i32::from(critical.contains(&m.id)));
        if let Some(n) = s.nodes.get(id) {
            x.el("TotalSlack", n.total * 10);
        }
        if let Some(c) = it.get("fixedCost").and_then(money_cents) {
            x.el("FixedCost", amount(c));
            x.el("FixedCostAccrual", accrual(m.fixed_cost_accrual));
        }
        if m.kind != Kind::Summary {
            x.el("PercentComplete", m.percent);
            if let Some(a) = m.actual_start {
                x.el("ActualStart", dt(a));
            }
            if let Some(a) = m.actual_finish {
                x.el("ActualFinish", dt(a));
            }
            if let Some(c) = it.get("actualCost").and_then(money_cents) {
                x.el("ActualCost", amount(c));
            }
            if let Some(r) = m.remaining {
                x.el("RemainingDuration", dur(r));
            }
        }
        let code = match m.constraint {
            crate::model::ConstraintType::Asap => 0,
            crate::model::ConstraintType::Alap => 1,
            crate::model::ConstraintType::Mso => 2,
            crate::model::ConstraintType::Mfo => 3,
            crate::model::ConstraintType::Snet => 4,
            crate::model::ConstraintType::Snlt => 5,
            crate::model::ConstraintType::Fnet => 6,
            crate::model::ConstraintType::Fnlt => 7,
        };
        x.el("ConstraintType", code);
        x.el("CalendarUID", explicit_cal.copied().unwrap_or(-1));
        if let Some(c) = m.constraint_at {
            x.el("ConstraintDate", dt(c));
        }
        if let Some(d) = m.deadline {
            x.el("Deadline", dt(d));
        }
        // Leveling delay (§7.13): elapsed in both formats, in elapsed days.
        if m.leveling_delay > 0 {
            x.el("LevelingDelay", m.leveling_delay * 10);
            x.el("LevelingDelayFormat", 8);
        }
        if !m.use_resource_calendars {
            x.el("IgnoreResourceCalendar", 1);
        }
        for l in doc.get("links").and_then(Value::as_array).into_iter().flatten().filter(|l| l["to"] == id) {
            let from = l["from"].as_str().unwrap_or("");
            let what = format!("{from} → {id}");
            let Some(pu) = uid_of.get(from) else { continue };
            match l["strength"].as_str() {
                Some("info") => {
                    report.note("HIT-X302", Level::Lost, "export.x302", what);
                    continue;
                }
                Some("preferred") => report.note("HIT-X303", Level::Approximated, "export.x303", what.clone()),
                _ => {}
            }
            if l.get("lagCalendar").is_some() {
                report.note("HIT-X304", Level::Approximated, "export.x304", what.clone());
            }
            let kind = match l["type"].as_str().unwrap_or("FS") {
                "FF" => 0,
                "SF" => 2,
                "SS" => 3,
                _ => 1,
            };
            let (lag, fmt) = match l["lag"].as_str() {
                None => (0, 7),
                Some(p) if p.ends_with('%') => (p.trim_end_matches('%').parse::<i64>().unwrap_or(0), 19),
                Some(t) => (parse_duration(t, item_mpd(id)).unwrap_or(0) * 10, 7),
            };
            x.open("PredecessorLink");
            x.el("PredecessorUID", pu);
            x.el("Type", kind);
            x.el("CrossProject", 0);
            x.el("LinkLag", lag);
            x.el("LagFormat", fmt);
            x.close("PredecessorLink");
            report.count("links", 1);
        }
        for b in &baselines {
            let Some(n) = b["id"].as_str().and_then(|i| bl_number.get(i)) else { continue };
            let Some(e) = b["items"].get(id) else { continue };
            let (Some(bs), Some(bf)) = (e["start"].as_str().and_then(crate::calendar::parse_instant), e["finish"].as_str().and_then(crate::calendar::parse_instant)) else { continue };
            x.open("Baseline");
            x.el("Number", n);
            x.el("Start", dt(bs.0));
            x.el("Finish", dt(bf.0));
            let bd = e["duration"].as_str().and_then(|d| parse_duration(d, item_mpd(id))).unwrap_or_else(|| cal.work_between(bs.0, bf.0));
            x.el("Duration", dur(if m.kind == Kind::Milestone { 0 } else { bd }));
            x.el("DurationFormat", 7);
            if let Some(c) = e.get("cost").and_then(money_cents) {
                x.el("Cost", amount(c));
            }
            x.close("Baseline");
        }
        x.close("Task");
        report.count(match m.kind {
            Kind::Summary => "summaries",
            Kind::Milestone => "milestones",
            Kind::Task => "tasks",
        }, 1);
    }
    x.close("Tasks");

    x.open("Resources");
    for r in &resources {
        let Some(id) = r["id"].as_str() else { continue };
        let rtype = r["type"].as_str().unwrap_or("work");
        x.open("Resource");
        x.el("UID", res_uid[id]);
        x.el("ID", res_uid[id]);
        x.el("Name", r["name"].as_str().unwrap_or(id));
        x.el("Type", match rtype {
            "material" => 0,
            "cost" => 2,
            _ => 1,
        });
        x.el("IsNull", 0);
        if rtype == "material" {
            if let Some(u) = r["unit"].as_str() {
                x.el("MaterialLabel", u);
            }
        }
        if let Some(c) = r["code"].as_str() {
            x.el("Code", c);
        }
        if let Some(g) = r["company"].as_str().or(r["group"].as_str()) {
            x.el("Group", g);
        }
        if let Some(e) = r["email"].as_str() {
            x.el("EmailAddress", e);
        }
        if rtype == "work" {
            let max = r.get("maxUnits").and_then(milli).unwrap_or(1000);
            x.el("MaxUnits", rate_text(max / 10));
            if r["availability"].as_array().is_some_and(|a| !a.is_empty()) {
                report.note("HIT-X307", Level::Lost, "export.x307_availability", r["name"].as_str().unwrap_or("").to_string());
            }
        }
        let rates: Vec<&Value> = r["rates"].as_array().into_iter().flatten().collect();
        let first = rates.first().copied();
        let get = |v: Option<&Value>, k: &str| v.and_then(|x| x.get(k)).and_then(cents).unwrap_or(0);
        if rtype != "cost" {
            let std = if rtype == "material" { get(first, "perUnit") } else { get(first, "hour") };
            x.el("StandardRate", rate_text(std));
            x.el("StandardRateFormat", 2);
            if rtype == "work" {
                x.el("OvertimeRate", rate_text(get(first, "overtime")));
                x.el("OvertimeRateFormat", 2);
            }
            x.el("CostPerUse", amount(get(first, "perUse")));
        }
        if let Some(c) = res_cal.get(id) {
            x.el("CalendarUID", c);
        }
        if rtype == "cost" {
            x.el("IsCostResource", 1);
        }
        if let Some(r) = plan.resources.iter().find(|q| q.id == id) {
            x.el("AccrueAt", accrual(r.accrue));
        }
        if rates.len() > 1 {
            x.open("Rates");
            for (i, rt) in rates.iter().enumerate() {
                let from = if i == 0 { "1984-01-01T00:00:00".to_string() } else { rt["from"].as_str().and_then(crate::calendar::parse_instant).map_or("1984-01-01T00:00:00".into(), |t| dt(t.0)) };
                let to = rates.get(i + 1).and_then(|n| n["from"].as_str()).and_then(crate::calendar::parse_instant).map_or("2049-12-31T23:59:00".into(), |t| dt(t.0 - 1));
                x.open("Rate");
                x.el("RatesFrom", from);
                x.el("RatesTo", to);
                x.el("RateTable", 0);
                let std = if rtype == "material" { get(Some(rt), "perUnit") } else { get(Some(rt), "hour") };
                x.el("StandardRate", rate_text(std));
                x.el("StandardRateFormat", 2);
                x.el("OvertimeRate", rate_text(get(Some(rt), "overtime")));
                x.el("OvertimeRateFormat", 2);
                x.el("CostPerUse", amount(get(Some(rt), "perUse")));
                x.close("Rate");
            }
            x.close("Rates");
        }
        x.close("Resource");
        report.count("resources", 1);
        if r["kind"] == "external" || r.get("aliases").is_some() {
            report.note("HIT-X307", Level::Lost, "export.x307_origin", r["name"].as_str().unwrap_or(id).to_string());
        }
    }
    x.close("Resources");

    x.open("Assignments");
    let mut auid = 1;
    for a in &plan.assignments {
        let (Some(tu), Some(ru)) = (uid_of.get(a.task.as_str()), res_uid.get(a.resource.as_str())) else { continue };
        let Some(r) = plan.resources.iter().find(|r| r.id == a.resource) else { continue };
        let Some(m) = item_of(&a.task) else { continue };
        let (start, finish) = s.dates(&a.task).unwrap_or((plan.start, plan.start));
        x.open("Assignment");
        x.el("UID", auid);
        x.el("TaskUID", tu);
        x.el("ResourceUID", ru);
        if r.rtype == crate::resources::ResourceType::Cost {
            x.el("Cost", amount(a.amount));
        }
        x.el("Finish", dt(finish));
        x.el("Start", dt(start));
        let (units, work) = match r.rtype {
            crate::resources::ResourceType::Work => (a.units, m.duration * a.units / 1000),
            // A material's quantity is written as work hours, as MS Project does.
            crate::resources::ResourceType::Material => (a.quantity, a.quantity * 60 / 1000),
            crate::resources::ResourceType::Cost => (1000, 0),
        };
        x.el("Units", rate_text(units / 10));
        x.el("Work", dur(work));
        if a.overtime > 0 {
            x.el("OvertimeWork", dur(a.overtime));
        }
        if let Some(w) = a.actual_work {
            x.el("ActualWork", dur(w));
        }
        x.el("WorkContour", 0);
        x.close("Assignment");
        auid += 1;
    }
    x.close("Assignments");
    report.count("assignments", (auid - 1) as usize);
    x.depth = 0;
    x.out.push_str("</Project>\n");

    if let Some(t) = doc.get("triggers").and_then(Value::as_array).filter(|t| !t.is_empty()) {
        for tr in t {
            report.note("HIT-X301", Level::Lost, "export.x301", tr["id"].as_str().unwrap_or("?").to_string());
        }
    }
    // Responsible and blocked (§7.14) have no MS Project field.
    for it in doc.get("items").and_then(Value::as_array).into_iter().flatten() {
        if it.get("responsible").is_some() || it.get("blocked").is_some_and(|b| b != &Value::Bool(false)) {
            report.note("HIT-X309", Level::Lost, "export.x309", it["name"].as_str().or(it["id"].as_str()).unwrap_or("?").to_string());
        }
    }
    if let Some(v) = doc.get("views").and_then(Value::as_array).filter(|v| !v.is_empty()) {
        for view in v {
            report.note("HIT-X308", Level::Lost, "export.x308", view["id"].as_str().unwrap_or("?").to_string());
        }
    }
    Ok((x.out, report))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn plan() -> Value {
        json!({"hitos": "0.1", "project": {"id": "p", "name": "Obra & Co", "start": "2027-01-04", "calendar": "c", "baseline": "BL0"},
            "calendars": [{"id": "c", "name": "Oficina", "workdays": [1, 2, 3, 4, 5], "shifts": ["08:00-12:00", "13:00-17:00"],
                "week": {"5": ["08:00-14:00"]}, "holidays": ["2027-01-06"],
                "exceptions": [{"date": "2027-01-09", "shifts": ["09:00-13:00"]}, {"every": "year", "date": "12-25"}]}],
            "items": [
                {"id": "F", "type": "summary", "name": "Fase"},
                {"id": "A", "type": "task", "name": "A", "duration": "P2D", "parent": "F", "fixedCost": 100.5},
                {"id": "B", "type": "task", "name": "B", "duration": "PT4H", "parent": "F", "constraint": {"type": "SNET", "date": "2027-01-07T08:00"}, "levelingDelay": "P2D"},
                {"id": "M", "type": "milestone", "name": "Fin", "deadline": "2027-01-20"}],
            "links": [{"from": "A", "to": "B", "type": "SS", "lag": "P1D"}, {"from": "F", "to": "M"},
                      {"from": "A", "to": "M", "type": "FF", "lag": "-50%", "strength": "info"}],
            "resources": [{"id": "R-ana", "name": "Ana", "type": "work", "maxUnits": 0.5, "rates": [{"hour": 40, "perUse": 10}]},
                          {"id": "R-h", "name": "Hormigón", "type": "material", "unit": "m3", "rates": [{"perUnit": 92}]}],
            "assignments": [{"task": "A", "resource": "R-ana", "units": 0.5}, {"task": "A", "resource": "R-h", "quantity": 38}],
            "baselines": [{"id": "BL0", "items": {"A": {"start": "2027-01-04T08:00", "finish": "2027-01-05T17:00", "cost": 50}}}],
            "triggers": [{"id": "TR-1", "on": {"event": "hitos.item.completed"}, "do": []}]})
    }

    #[test]
    fn escribe_mspdi_en_orden_y_con_informe() {
        let (xml, report) = export_mspdi(&plan(), crate::i18n::Lang::Es).unwrap();
        assert!(xml.contains("<Title>Obra &amp; Co</Title>"));
        assert!(xml.contains("<OutlineNumber>1.2</OutlineNumber>"));
        assert!(xml.contains("<LinkLag>4800</LinkLag>"));
        // 2 elapsed days = 2880 minutes, in tenths; format 8 = elapsed days.
        assert!(xml.contains("<LevelingDelay>28800</LevelingDelay>") && xml.contains("<LevelingDelayFormat>8</LevelingDelayFormat>"));
        assert!(xml.contains("<FixedCost>10050</FixedCost>"));
        assert!(xml.contains("<CostPerUse>1000</CostPerUse>"));
        assert!(xml.contains("<MaxUnits>0.50</MaxUnits>"));
        assert!(xml.contains("<Work>PT38H0M0S</Work>"));
        assert!(xml.contains("<ToTime>14:00:00</ToTime>"));
        assert!(xml.contains("<FromDate>2027-12-25T00:00:00</FromDate>"));
        assert!(report.notes.contains_key("HIT-X301"));
        assert_eq!(report.notes["HIT-X302"].items, vec!["A → M"]);
        // Duration comes after Start and Finish, as the schema requires.
        let t = xml.find("<Name>A</Name>").unwrap();
        let part = &xml[t..];
        assert!(part.find("<Finish>").unwrap() < part.find("<Duration>").unwrap());
        assert!(part.find("<ConstraintType>").unwrap() < part.find("<CalendarUID>").unwrap());
    }

    #[test]
    fn ida_y_vuelta_conserva_las_fechas() {
        let doc = plan();
        let (xml, _) = export_mspdi(&doc, crate::i18n::Lang::Es).unwrap();
        let (back, _) = crate::mspdi::import_mspdi(&xml, crate::i18n::Lang::Es).unwrap();
        let (a, _) = crate::schedule_document(&doc, Options::default()).unwrap();
        let (b, _) = crate::schedule_document(&back, Options::default()).unwrap();
        // Rows are reimported as T<uid>, in the same order.
        let ids = ["F", "A", "B", "M"];
        for (i, id) in ids.iter().enumerate() {
            let t = format!("T{}", i + 1);
            for k in ["start", "finish"] {
                assert_eq!(a["computed"]["items"][id][k], b["computed"]["items"][&t][k], "{id} {k}");
            }
        }
        assert_eq!(back["items"][1]["fixedCost"], json!(100.5));
        assert_eq!(back["items"][2]["levelingDelay"], json!("P2D"));
        assert_eq!(back["resources"][0]["maxUnits"], json!(0.5));
        assert_eq!(back["assignments"][1]["quantity"], json!(38));
    }
}
