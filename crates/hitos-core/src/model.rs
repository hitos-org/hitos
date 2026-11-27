// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Input model and validation. Reads a JSON document without altering its unknown fields.

use crate::calendar::{parse_duration, parse_instant, Calendar, Shifts};
use crate::i18n::{Lang, Msg};
use crate::msg;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// A problem in the document or the computation. The text is stored untranslated (`msg`) and
/// shown in the requested language with `message(lang)` or `to_json(lang)`.
#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub code: &'static str,
    pub severity: &'static str,
    pub path: String,
    pub msg: Msg,
}

impl Diagnostic {
    pub fn error(code: &'static str, path: impl Into<String>, msg: Msg) -> Diagnostic {
        Diagnostic { code, severity: "error", path: path.into(), msg }
    }
    pub fn warning(code: &'static str, path: impl Into<String>, msg: Msg) -> Diagnostic {
        Diagnostic { code, severity: "warning", path: path.into(), msg }
    }
    pub fn message(&self, lang: Lang) -> String {
        self.msg.render(lang)
    }
    pub fn to_json(&self, lang: Lang) -> Value {
        json!({"code": self.code, "severity": self.severity, "path": self.path, "message": self.message(lang)})
    }
    pub fn is_error(&self) -> bool {
        self.severity == "error"
    }
    /// Prepends a translatable context: "operation 2: …".
    pub fn within(mut self, context: Msg) -> Diagnostic {
        self.msg = msg!("diag.context", context = context, message = self.msg);
        self
    }
}

fn err(code: &'static str, path: String, msg: Msg) -> Diagnostic {
    Diagnostic::error(code, path, msg)
}
fn warn(code: &'static str, path: String, msg: Msg) -> Diagnostic {
    Diagnostic::warning(code, path, msg)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Task,
    Milestone,
    Summary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkType {
    FS,
    SS,
    FF,
    SF,
}

impl LinkType {
    pub fn as_str(self) -> &'static str {
        match self {
            LinkType::FS => "FS",
            LinkType::SS => "SS",
            LinkType::FF => "FF",
            LinkType::SF => "SF",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConstraintType {
    Asap,
    Alap,
    Snet,
    Fnet,
    Snlt,
    Fnlt,
    Mso,
    Mfo,
}

impl ConstraintType {
    pub fn as_str(self) -> &'static str {
        match self {
            ConstraintType::Asap => "ASAP",
            ConstraintType::Alap => "ALAP",
            ConstraintType::Snet => "SNET",
            ConstraintType::Fnet => "FNET",
            ConstraintType::Snlt => "SNLT",
            ConstraintType::Fnlt => "FNLT",
            ConstraintType::Mso => "MSO",
            ConstraintType::Mfo => "MFO",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Item {
    pub id: String,
    pub kind: Kind,
    pub parent: Option<String>,
    pub calendar: String,
    pub duration: i64,
    pub constraint: ConstraintType,
    pub constraint_at: Option<i64>,
    pub deadline: Option<i64>,
    pub actual_start: Option<i64>,
    pub actual_finish: Option<i64>,
    pub percent: i64,
    /// Re-estimated remaining duration; if missing, it is the uncompleted part of `duration`.
    pub remaining: Option<i64>,
    /// Fixed cost of the task, in cents.
    pub fixed_cost: i64,
    /// Recorded actual cost, in cents; if missing, estimated from progress.
    pub actual_cost: Option<i64>,
    /// When the fixed cost falls in time (`fixedCostAccrual`).
    pub fixed_cost_accrual: crate::resources::Accrue,
    /// Schedule with its resources' calendars (by default, as in MS Project).
    pub use_resource_calendars: bool,
    /// Item from another referenced plan (§5.5): does not count for this plan's finish or critical path.
    pub external: bool,
    /// Leveling delay (§7.13), in working minutes of its calendar.
    pub leveling_delay: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lag {
    Minutes(i64),
    /// Percentage of the predecessor's duration.
    Percent(i64),
}

#[derive(Clone, Debug)]
pub struct Link {
    pub from: String,
    pub to: String,
    pub kind: LinkType,
    pub lag: Lag,
    pub lag_calendar: Option<String>,
    pub info: bool,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub start: i64,
    pub calendar: String,
    pub status_date: Option<i64>,
    pub calendars: BTreeMap<String, Calendar>,
    /// Resolved calendars for display (`computed.calendars`).
    pub calendar_info: BTreeMap<String, Value>,
    pub items: Vec<Item>,
    pub links: Vec<Link>,
    /// Active baseline (`project.baseline`): start and finish of each item.
    pub baseline: Option<Baseline>,
    pub resources: Vec<crate::resources::Resource>,
    pub assignments: Vec<crate::resources::Assignment>,
    pub currency: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Baseline {
    pub id: String,
    pub items: BTreeMap<String, (i64, i64)>,
    /// Cost of each item in the baseline, in cents, if stored.
    pub costs: BTreeMap<String, i64>,
    /// Summary tasks with own assignments (§7.9): cost of those assignments in the baseline.
    pub own_costs: BTreeMap<String, i64>,
}

/// Date without time in a finish limit: counts up to the end of that day.
fn finish_instant(s: &str) -> Option<i64> {
    let (t, timed) = parse_instant(s)?;
    Some(if timed { t } else { t + 1440 })
}

fn start_instant(s: &str) -> Option<i64> {
    parse_instant(s).map(|x| x.0)
}

/// `["08:00-12:00", "13:00-17:00"]` → spans in minutes of the day, sorted and non-overlapping.
fn parse_shifts(v: &Value, path: &str, out: &mut Vec<Diagnostic>) -> Option<Vec<(i64, i64)>> {
    let mut shifts: Vec<(i64, i64)> = Vec::new();
    for s in v.as_array()? {
        let parsed = s.as_str().and_then(|s| {
            let (x, y) = s.split_once('-')?;
            let f = |v: &str| -> Option<i64> {
                let (h, m) = v.split_once(':')?;
                Some(h.parse::<i64>().ok()? * 60 + m.parse::<i64>().ok()?)
            };
            Some((f(x)?, f(y)?))
        });
        match parsed {
            Some((a, b)) if a < b && b <= 1440 && shifts.last().map_or(true, |l| l.1 <= a) => shifts.push((a, b)),
            _ => {
                out.push(err("HIT-E012", path.to_string(), msg!("diag.bad_shift", value = s)));
                return None;
            }
        }
    }
    Some(shifts)
}

/// An already resolved calendar, with its `base` inheritance applied.
#[derive(Clone)]
struct Resolved {
    week: [Shifts; 7],
    /// Working days and "normal" hours: what a child that changes only one of the two inherits.
    workdays: Vec<i64>,
    shifts: Shifts,
    days: BTreeMap<i64, Shifts>,
    yearly: BTreeMap<(i64, i64), Shifts>,
    minutes_per_day: Option<i64>,
    /// Effective exceptions for display, each with the calendar it comes from (`source`).
    shown: Vec<(Option<i64>, Value)>,
}

fn shift_text(s: &Shifts) -> Value {
    json!(s.iter().map(|(a, b)| format!("{:02}:{:02}-{:02}:{:02}", a / 60, a % 60, b / 60, b % 60)).collect::<Vec<_>>())
}

fn resolve_calendar(
    id: &str,
    raw: &BTreeMap<String, (usize, Value)>,
    done: &mut BTreeMap<String, Option<Resolved>>,
    stack: &mut Vec<String>,
    out: &mut Vec<Diagnostic>,
) -> Option<Resolved> {
    if let Some(r) = done.get(id) {
        return r.clone();
    }
    let (i, c) = raw.get(id)?;
    let path = format!("/calendars/{i}");
    stack.push(id.to_string());
    let base = match c.get("base").and_then(Value::as_str) {
        None => None,
        Some(b) if stack.iter().any(|x| x == b) => {
            out.push(err("HIT-E014", format!("{path}/base"), msg!("diag.calendar_cycle", chain = format!("{} → {b}", stack.join(" → ")))));
            stack.pop();
            done.insert(id.to_string(), None);
            return None;
        }
        Some(b) if b == "standard" && !raw.contains_key(b) => Some(standard_resolved()),
        Some(b) => match raw.contains_key(b) {
            false => {
                out.push(err("HIT-E014", format!("{path}/base"), msg!("diag.missing_base_calendar", id = b)));
                None
            }
            true => resolve_calendar(b, raw, done, stack, out),
        },
    };
    stack.pop();
    let mut r = base.unwrap_or_else(standard_resolved);
    let inherited = c.get("base").is_some();
    if !inherited {
        r.shown.clear();
        r.days.clear();
        r.yearly.clear();
        r.minutes_per_day = None;
    }
    // Inheritance shows which calendar each exception comes from.
    let given_shifts = match c.get("shifts") {
        Some(v) => parse_shifts(v, &format!("{path}/shifts"), out),
        None => None,
    };
    let given_days: Option<Vec<i64>> =
        c.get("workdays").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_i64).filter(|d| (1..=7).contains(d)).collect());
    if !inherited || given_shifts.is_some() || given_days.is_some() {
        r.shifts = given_shifts.unwrap_or_else(|| if inherited { r.shifts.clone() } else { vec![(480, 720), (780, 1020)] });
        r.workdays = given_days.unwrap_or_else(|| if inherited { r.workdays.clone() } else { vec![1, 2, 3, 4, 5] });
        r.week = Default::default();
        for d in &r.workdays {
            r.week[(*d - 1) as usize] = r.shifts.clone();
        }
    }
    // Own hours for a weekday: {"5": ["08:00-14:00"]}; [] = non-working.
    for (k, v) in c.get("week").and_then(Value::as_object).into_iter().flatten() {
        match k.parse::<usize>().ok().filter(|d| (1..=7).contains(d)) {
            Some(d) => {
                if let Some(sh) = parse_shifts(v, &format!("{path}/week/{k}"), out) {
                    r.week[d - 1] = sh;
                }
            }
            None => out.push(err("HIT-E012", format!("{path}/week/{k}"), msg!("diag.bad_weekday", value = k))),
        }
    }
    if let Some(h) = c.get("hoursPerDay") {
        match h.as_f64().filter(|h| *h > 0.0 && *h <= 24.0) {
            Some(h) => r.minutes_per_day = Some((h * 60.0).round() as i64),
            None => out.push(err("HIT-E012", format!("{path}/hoursPerDay"), msg!("diag.hours_per_day"))),
        }
    }
    // Own exceptions override inherited ones on the same day.
    let mut own = Vec::new();
    if let Some(a) = c.get("holidays").and_then(Value::as_array) {
        for h in a {
            match h.as_str().and_then(start_instant) {
                Some(t) => {
                    let d = t.div_euclid(1440);
                    r.days.insert(d, vec![]);
                    own.push((Some(d), json!({"date": &h.as_str().unwrap()[..10], "shifts": [], "source": id})));
                }
                None => out.push(err("HIT-E012", format!("{path}/holidays"), msg!("diag.bad_date", value = h))),
            }
        }
    }
    // Exceptions: one day ("date"), a range ("from", "to") or every year ("every": "year", "date": "MM-DD").
    for (j, e) in c.get("exceptions").and_then(Value::as_array).into_iter().flatten().enumerate() {
        let ep = format!("{path}/exceptions/{j}");
        let sh = match e.get("shifts") {
            Some(v) => match parse_shifts(v, &format!("{ep}/shifts"), out) {
                Some(x) => x,
                None => continue,
            },
            None => vec![],
        };
        let mut shown = e.clone();
        shown["shifts"] = shift_text(&sh);
        shown["source"] = json!(id);
        let day = |k: &str| e.get(k).and_then(Value::as_str).and_then(start_instant).map(|t| t.div_euclid(1440));
        if e.get("every").and_then(Value::as_str) == Some("year") {
            let md = e.get("date").and_then(Value::as_str).and_then(|s| {
                let (m, d) = s.split_once('-')?;
                Some((m.parse::<i64>().ok()?, d.parse::<i64>().ok()?))
            });
            match md.filter(|(m, d)| (1..=12).contains(m) && (1..=31).contains(d)) {
                Some(k) => {
                    r.yearly.insert(k, sh);
                    own.push((Some(-(k.0 * 100 + k.1)), shown));
                }
                None => out.push(err("HIT-E012", format!("{ep}/date"), msg!("diag.yearly_format"))),
            }
        } else if let Some(d) = day("date") {
            r.days.insert(d, sh);
            own.push((Some(d), shown));
        } else if let (Some(a), Some(b)) = (day("from"), day("to")) {
            if b < a || b - a > 3660 {
                out.push(err("HIT-E012", ep, msg!("diag.bad_exception_range")));
                continue;
            }
            for d in a..=b {
                r.days.insert(d, sh.clone());
            }
            own.push((None, shown));
        } else {
            out.push(err("HIT-E012", ep, msg!("diag.exception_needs_date")));
        }
    }
    let keys: BTreeSet<i64> = own.iter().filter_map(|(k, _)| *k).collect();
    r.shown.retain(|(k, _)| k.map_or(true, |k| !keys.contains(&k)));
    r.shown.extend(own);
    done.insert(id.to_string(), Some(r.clone()));
    Some(r)
}

fn standard_resolved() -> Resolved {
    let shifts = vec![(480, 720), (780, 1020)];
    let mut week: [Shifts; 7] = Default::default();
    for w in week.iter_mut().take(5) {
        *w = shifts.clone();
    }
    Resolved { week, workdays: vec![1, 2, 3, 4, 5], shifts, days: BTreeMap::new(), yearly: BTreeMap::new(), minutes_per_day: None, shown: vec![] }
}

/// What is published in `computed.calendars`: the resolved week, hours per day and week, base and effective exceptions.
fn calendar_info(c: &Calendar, base: Option<&str>, shown: &[(Option<i64>, Value)]) -> Value {
    let week: serde_json::Map<String, Value> = (0..7).map(|d| ((d + 1).to_string(), shift_text(&c.week[d]))).collect();
    let per_week: i64 = c.week.iter().flatten().map(|(a, b)| b - a).sum();
    json!({
        "week": week,
        "hoursPerDay": c.minutes_per_day as f64 / 60.0,
        "hoursPerWeek": per_week as f64 / 60.0,
        "base": base,
        "exceptions": shown.iter().map(|(_, v)| v.clone()).collect::<Vec<_>>(),
    })
}

fn parse_calendars(doc: &Value, out: &mut Vec<Diagnostic>) -> (BTreeMap<String, Calendar>, BTreeMap<String, Value>) {
    let mut map = BTreeMap::new();
    let mut info = BTreeMap::new();
    map.insert("standard".to_string(), Calendar::standard("standard"));
    let mut raw = BTreeMap::new();
    for (i, c) in doc.get("calendars").and_then(Value::as_array).into_iter().flatten().enumerate() {
        match c.get("id").and_then(Value::as_str) {
            Some(id) => {
                raw.insert(id.to_string(), (i, c.clone()));
            }
            None => out.push(err("HIT-E011", format!("/calendars/{i}"), msg!("diag.calendar_no_id"))),
        }
    }
    let mut done = BTreeMap::new();
    for (id, (i, c)) in &raw {
        let Some(r) = resolve_calendar(id, &raw, &mut done, &mut vec![], out) else { continue };
        let mut cal = Calendar::new(id, r.week, BTreeSet::new());
        cal.days = r.days;
        cal.yearly = r.yearly;
        if let Some(m) = r.minutes_per_day {
            cal.minutes_per_day = m;
        }
        if cal.week.iter().all(Vec::is_empty) && cal.days.values().all(Vec::is_empty) {
            out.push(err("HIT-E013", format!("/calendars/{i}"), msg!("diag.calendar_no_work")));
            continue;
        }
        info.insert(id.clone(), calendar_info(&cal, c.get("base").and_then(Value::as_str), &r.shown));
        map.insert(id.clone(), cal);
    }
    if !info.contains_key("standard") {
        info.insert("standard".into(), calendar_info(&map["standard"], None, &[]));
    }
    (map, info)
}

fn find_secret(v: &Value, path: &str, out: &mut Vec<Diagnostic>) {
    const SECRET: [&str; 6] = ["password", "secret", "token", "apikey", "api_key", "credential"];
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                let low = k.to_lowercase();
                if SECRET.iter().any(|s| low.contains(s)) {
                    out.push(err("HIT-T007", format!("{path}/{k}"), msg!("diag.trigger_secret")));
                }
                find_secret(x, &format!("{path}/{k}"), out);
            }
        }
        Value::Array(a) => {
            for (i, x) in a.iter().enumerate() {
                find_secret(x, &format!("{path}/{i}"), out);
            }
        }
        _ => {}
    }
}

/// Format version this engine implements (`"hitos"`, §3.3).
pub const FORMAT: (u32, u32) = (0, 1);

/// `"MAJOR.MINOR"` of a document, if well formed.
pub fn format_of(doc: &Value) -> Option<(u32, u32)> {
    let (a, b) = doc.get("hitos")?.as_str()?.split_once('.')?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

/// Converts the document into a plan. Returns the plan if there are no errors, and all diagnostics.
pub fn parse_plan(doc: &Value) -> (Option<Plan>, Vec<Diagnostic>) {
    let mut d = Vec::new();
    if !doc.is_object() {
        d.push(err("HIT-E001", "".into(), msg!("diag.not_object")));
        return (None, d);
    }
    match (doc.get("hitos").and_then(Value::as_str), format_of(doc)) {
        (None, _) => d.push(err("HIT-E002", "/hitos".into(), msg!("diag.no_version"))),
        (Some(v), None) => d.push(err("HIT-E002", "/hitos".into(), msg!("diag.bad_version", version = v))),
        // Another major version: this engine does not know its rules (§3.3).
        (Some(v), Some((major, _))) if major != FORMAT.0 => {
            d.push(err("HIT-E002", "/hitos".into(), msg!("diag.unsupported_version", version = v, supported = format!("{}.{}", FORMAT.0, FORMAT.1))))
        }
        // A newer minor version: it is calculated, but it may use rules or members this engine does not know.
        (Some(v), Some((_, minor))) if minor > FORMAT.1 => d.push(Diagnostic::warning(
            "HIT-Q001",
            "/hitos",
            msg!("diag.newer_version", version = v, supported = format!("{}.{}", FORMAT.0, FORMAT.1)),
        )),
        _ => {}
    }
    let empty = json!({});
    let project = doc.get("project").unwrap_or(&empty);
    let (calendars, calendar_info) = parse_calendars(doc, &mut d);
    let start = match project.get("start").and_then(Value::as_str).and_then(start_instant) {
        Some(t) => t,
        None => {
            d.push(err("HIT-E003", "/project/start".into(), msg!("diag.no_start")));
            0
        }
    };
    let calendar = project.get("calendar").and_then(Value::as_str).unwrap_or("standard").to_string();
    if !calendars.contains_key(&calendar) {
        d.push(err("HIT-R001", "/project/calendar".into(), msg!("diag.missing_calendar", id = &calendar)));
    }
    let status_date = match project.get("statusDate") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let p = v.as_str().and_then(start_instant);
            if p.is_none() {
                d.push(err("HIT-E004", "/project/statusDate".into(), msg!("diag.bad_status_date")));
            }
            p
        }
    };

    let mut items = Vec::new();
    let mut explicit_cal = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let list = doc.get("items").and_then(Value::as_array);
    if list.is_none() {
        d.push(err("HIT-E005", "/items".into(), msg!("diag.no_items")));
    }
    for (i, it) in list.into_iter().flatten().enumerate() {
        let path = format!("/items/{i}");
        let Some(id) = it.get("id").and_then(Value::as_str) else {
            d.push(err("HIT-E006", format!("{path}/id"), msg!("diag.item_no_id")));
            continue;
        };
        if !seen.insert(id.to_string()) {
            d.push(err("HIT-R002", format!("{path}/id"), msg!("diag.duplicate_id", id = id)));
        }
        let kind = match it.get("type").and_then(Value::as_str) {
            Some("task") => Kind::Task,
            Some("milestone") => Kind::Milestone,
            Some("summary") => Kind::Summary,
            other => {
                d.push(err("HIT-E007", format!("{path}/type"), msg!("diag.bad_type", value = format!("{other:?}"))));
                Kind::Task
            }
        };
        let cal_id = it.get("calendar").and_then(Value::as_str).unwrap_or(&calendar).to_string();
        let mpd = match calendars.get(&cal_id) {
            Some(c) => c.minutes_per_day,
            None => {
                d.push(err("HIT-R001", format!("{path}/calendar"), msg!("diag.missing_calendar", id = &cal_id)));
                480
            }
        };
        let duration = match (kind, it.get("duration").and_then(Value::as_str)) {
            (Kind::Task, Some(s)) => match parse_duration(s, mpd) {
                Some(m) if m >= 0 => m,
                _ => {
                    d.push(err("HIT-E008", format!("{path}/duration"), msg!("diag.bad_duration", value = s)));
                    0
                }
            },
            (Kind::Task, None) => {
                d.push(err("HIT-E008", format!("{path}/duration"), msg!("diag.no_duration", id = id)));
                0
            }
            _ => 0,
        };
        let (constraint, constraint_at) = parse_constraint(it, &path, &mut d);
        let date = |key: &str, f: fn(&str) -> Option<i64>, d: &mut Vec<Diagnostic>| -> Option<i64> {
            let v = it.get(key)?;
            let p = v.as_str().and_then(f);
            if p.is_none() {
                d.push(err("HIT-E009", format!("{path}/{key}"), msg!("diag.bad_date", value = v)));
            }
            p
        };
        let deadline = date("deadline", finish_instant, &mut d);
        let actual_start = date("actualStart", start_instant, &mut d);
        let actual_finish = date("actualFinish", finish_instant, &mut d);
        let remaining = match it.get("remainingDuration") {
            None => None,
            Some(v) => match v.as_str().and_then(|s| parse_duration(s, mpd)).filter(|m| *m >= 0) {
                Some(m) => Some(m),
                None => {
                    d.push(err("HIT-E019", format!("{path}/remainingDuration"), msg!("diag.bad_remaining", value = v)));
                    None
                }
            },
        };
        // Elapsed time, as in MS Project: a day is 24 clock hours (§7.13).
        let leveling_delay = match it.get("levelingDelay") {
            None => 0,
            Some(v) => match v.as_str().and_then(|s| parse_duration(s, 1440)).filter(|m| *m >= 0) {
                Some(m) => m,
                None => {
                    d.push(err("HIT-E022", format!("{path}/levelingDelay"), msg!("diag.bad_leveling_delay", value = v)));
                    0
                }
            },
        };
        let percent = it.get("percentComplete").and_then(Value::as_i64).unwrap_or(0);
        if !(0..=100).contains(&percent) {
            d.push(err("HIT-E010", format!("{path}/percentComplete"), msg!("diag.percent_range")));
        }
        if actual_finish.is_some() && actual_start.is_none() {
            d.push(err("HIT-E010", format!("{path}/actualStart"), msg!("diag.finish_needs_start")));
        }
        if actual_start.is_none() && (percent > 0 || remaining.is_some()) {
            d.push(warn("HIT-Q030", format!("{path}/percentComplete"), msg!("diag.progress_without_start", id = id)));
        }
        if let Some(s) = status_date {
            for (key, v) in [("actualStart", actual_start), ("actualFinish", actual_finish)] {
                if v.is_some_and(|t| t > s) {
                    d.push(warn("HIT-Q031", format!("{path}/{key}"), msg!("diag.actual_after_status", id = id)));
                }
            }
        }
        let fixed_cost_accrual = crate::resources::Accrue::parse(it.get("fixedCostAccrual")).unwrap_or_else(|| {
            d.push(err("HIT-E030", format!("{path}/fixedCostAccrual"), msg!("diag.bad_accrue")));
            crate::resources::Accrue::Prorated
        });
        items.push(Item {
            id: id.to_string(),
            kind,
            parent: it.get("parent").and_then(Value::as_str).map(String::from),
            calendar: cal_id,
            duration,
            constraint,
            constraint_at,
            deadline,
            actual_start,
            actual_finish,
            percent: percent.clamp(0, 100),
            remaining,
            fixed_cost: it.get("fixedCost").and_then(crate::resources::cents).unwrap_or(0),
            actual_cost: it.get("actualCost").and_then(crate::resources::cents),
            fixed_cost_accrual,
            use_resource_calendars: it.get("useResourceCalendars").and_then(Value::as_bool).unwrap_or(true),
            external: it["ref"]["plan"].is_string(),
            leveling_delay,
        });
        if it.get("calendar").is_some() {
            explicit_cal.insert(id.to_string());
        }
    }

    let kinds: BTreeMap<&str, Kind> = items.iter().map(|i| (i.id.as_str(), i.kind)).collect();
    let item_cal: BTreeMap<&str, &String> = items.iter().map(|i| (i.id.as_str(), &i.calendar)).collect();
    for (i, it) in items.iter().enumerate() {
        if let Some(p) = &it.parent {
            match kinds.get(p.as_str()) {
                None => d.push(err("HIT-R003", format!("/items/{i}/parent"), msg!("diag.missing_parent", id = p))),
                Some(Kind::Summary) => {}
                Some(_) => d.push(err("HIT-G002", format!("/items/{i}/parent"), msg!("diag.parent_not_summary", id = p))),
            }
        }
    }
    check_hierarchy(&items, &mut d);

    let mut links = Vec::new();
    let mut with_pred = BTreeSet::new();
    let mut with_succ = BTreeSet::new();
    for (i, l) in doc.get("links").and_then(Value::as_array).into_iter().flatten().enumerate() {
        let path = format!("/links/{i}");
        let from = l.get("from").and_then(Value::as_str).unwrap_or("");
        let to = l.get("to").and_then(Value::as_str).unwrap_or("");
        let mut ok = true;
        for (name, id) in [("from", from), ("to", to)] {
            match kinds.get(id) {
                None => {
                    d.push(err("HIT-R003", format!("{path}/{name}"), msg!("diag.missing_item", id = format!("{id:?}"))));
                    ok = false;
                }
                _ => {}
            }
        }
        if from == to && ok {
            d.push(err("HIT-G001", path.clone(), msg!("diag.cycle", chain = format!("{from} → {from}"))));
            ok = false;
        }
        let kind = match l.get("type").and_then(Value::as_str).unwrap_or("FS") {
            "FS" => LinkType::FS,
            "SS" => LinkType::SS,
            "FF" => LinkType::FF,
            "SF" => LinkType::SF,
            o => {
                d.push(err("HIT-E014", format!("{path}/type"), msg!("diag.bad_link_type", value = o)));
                ok = false;
                LinkType::FS
            }
        };
        let lag_calendar = l.get("lagCalendar").and_then(Value::as_str).map(String::from);
        if let Some(c) = &lag_calendar {
            if !calendars.contains_key(c) {
                d.push(err("HIT-R001", format!("{path}/lagCalendar"), msg!("diag.missing_calendar", id = c)));
                ok = false;
            }
        }
        let lag_mpd = lag_calendar
            .as_ref()
            .or_else(|| item_cal.get(to).copied())
            .and_then(|c| calendars.get(c))
            .map_or(480, |c| c.minutes_per_day);
        let lag = match l.get("lag").and_then(Value::as_str) {
            None => Lag::Minutes(0),
            Some(s) => {
                let parsed = match s.strip_suffix('%') {
                    Some(p) => p.parse().ok().map(Lag::Percent),
                    None => parse_duration(s, lag_mpd).map(Lag::Minutes),
                };
                match parsed {
                    Some(v) => v,
                    None => {
                        d.push(err("HIT-E015", format!("{path}/lag"), msg!("diag.bad_lag", value = s)));
                        ok = false;
                        Lag::Minutes(0)
                    }
                }
            }
        };
        let strength = l.get("strength").and_then(Value::as_str).unwrap_or("hard");
        if !["hard", "preferred", "info"].contains(&strength) {
            d.push(err("HIT-E016", format!("{path}/strength"), msg!("diag.bad_strength", value = strength)));
            ok = false;
        }
        if ok {
            // A relation with a summary task applies to all its tasks: towards it, each one waits;
            // from it, the successor waits for all of them.
            // The usual case is a relation between tasks: without a summary task there is nothing to expand or walk.
            let summary = |id: &str| kinds.get(id) == Some(&Kind::Summary);
            let (fs, ts) = if summary(from) || summary(to) { (leaves(&items, from), leaves(&items, to)) } else { (vec![from.to_string()], vec![to.to_string()]) };
            if (summary(from) || summary(to)) && (fs.iter().any(|x| ts.contains(x)) || is_ancestor(&items, from, to) || is_ancestor(&items, to, from)) {
                d.push(err("HIT-G004", path.clone(), msg!("diag.nested_link", from = from, to = to)));
                continue;
            }
            if fs.is_empty() || ts.is_empty() {
                d.push(warn("HIT-Q022", path.clone(), msg!("diag.empty_summary_link")));
                continue;
            }
            for f in &fs {
                for t in &ts {
                    with_succ.insert(f.clone());
                    with_pred.insert(t.clone());
                    links.push(Link { from: f.clone(), to: t.clone(), kind, lag, lag_calendar: lag_calendar.clone(), info: strength == "info" });
                }
            }
        }
    }

    if !d.iter().any(Diagnostic::is_error) {
        for (i, it) in items.iter().enumerate() {
            if it.kind == Kind::Summary {
                continue;
            }
            if !with_succ.contains(&it.id) && it.kind == Kind::Task {
                d.push(warn("HIT-Q020", format!("/items/{i}"), msg!("diag.no_successor", id = &it.id)));
            }
            if !with_pred.contains(&it.id) && it.kind == Kind::Task && items.len() > 1 && it.constraint_at.is_none() {
                d.push(warn("HIT-Q021", format!("/items/{i}"), msg!("diag.no_predecessor", id = &it.id)));
            }
        }
    }

    if let Some(t) = doc.get("triggers") {
        find_secret(t, "/triggers", &mut d);
        for (i, tr) in t.as_array().into_iter().flatten().enumerate() {
            let ev = tr.get("on").and_then(|o| o.get("event")).and_then(Value::as_str).unwrap_or("");
            if !crate::events::EVENT_TYPES.contains(&ev) {
                d.push(warn("HIT-T008", format!("/triggers/{i}/on/event"), msg!("diag.unknown_event", event = format!("{ev:?}"))));
            }
            if let Some(Err(e)) = tr.get("if").and_then(Value::as_str).map(crate::triggers::compile) {
                d.push(warn("HIT-T009", format!("/triggers/{i}/if"), msg!("diag.bad_cel", error = e)));
            }
        }
    }

    let baseline = parse_baselines(doc, project, &mut d);
    let resources = crate::resources::parse_resources(doc, &calendars, start_instant, &mut d);
    let assignments = crate::resources::parse_assignments(doc, &items, &resources, &mut d);
    // Weekly overview (§4.5, §7.14): who answers for an item, and why it is blocked.
    for (i, it) in doc.get("items").and_then(Value::as_array).into_iter().flatten().enumerate() {
        match it.get("responsible") {
            None => {}
            Some(Value::String(r)) if resources.iter().any(|x| x.id == *r) => {}
            Some(Value::String(r)) => d.push(err("HIT-R003", format!("/items/{i}/responsible"), msg!("diag.missing_resource", id = r))),
            Some(_) => d.push(err("HIT-E023", format!("/items/{i}/responsible"), msg!("diag.bad_responsible"))),
        }
        if it.get("blocked").is_some_and(|b| !b.is_string() && !b.is_boolean()) {
            d.push(err("HIT-E023", format!("/items/{i}/blocked"), msg!("diag.bad_blocked")));
        }
    }
    let mut calendars = calendars;
    if !d.iter().any(Diagnostic::is_error) {
        crate::resources::effective_calendars(&mut items, &explicit_cal, &assignments, &resources, &mut calendars, start, &mut d);
    }
    let currency = project.get("currency").and_then(Value::as_str).map(String::from);
    let has_err = d.iter().any(Diagnostic::is_error);
    let plan = (!has_err).then_some(Plan { start, calendar, status_date, calendars, calendar_info, items, links, baseline, resources, assignments, currency });
    (plan, d)
}

/// Validates `baselines` and returns the active one. An item without baseline is not an error: it may be new.
fn parse_baselines(doc: &Value, project: &Value, d: &mut Vec<Diagnostic>) -> Option<Baseline> {
    let active = project.get("baseline").and_then(Value::as_str);
    let mut found = None;
    let mut seen = BTreeSet::new();
    for (i, b) in doc.get("baselines").and_then(Value::as_array).into_iter().flatten().enumerate() {
        let path = format!("/baselines/{i}");
        let Some(id) = b.get("id").and_then(Value::as_str) else {
            d.push(err("HIT-E020", format!("{path}/id"), msg!("diag.baseline_no_id")));
            continue;
        };
        if !seen.insert(id) {
            d.push(err("HIT-R002", format!("{path}/id"), msg!("diag.duplicate_id", id = id)));
        }
        let mut items = BTreeMap::new();
        let mut costs = BTreeMap::new();
        let mut own_costs = BTreeMap::new();
        for (k, v) in b.get("items").and_then(Value::as_object).into_iter().flatten() {
            if let Some(c) = v.get("cost").and_then(crate::resources::cents) {
                costs.insert(k.clone(), c);
            }
            if let Some(c) = v.get("ownCost").and_then(crate::resources::cents) {
                own_costs.insert(k.clone(), c);
            }
            let s = v.get("start").and_then(Value::as_str).and_then(start_instant);
            let f = v.get("finish").and_then(Value::as_str).and_then(finish_instant);
            match (s, f) {
                (Some(s), Some(f)) => {
                    items.insert(k.clone(), (s, f));
                }
                _ => d.push(err("HIT-E020", format!("{path}/items/{k}"), msg!("diag.baseline_dates"))),
            }
        }
        if Some(id) == active {
            found = Some(Baseline { id: id.to_string(), items, costs, own_costs });
        }
    }
    if let (Some(a), None) = (active, &found) {
        d.push(err("HIT-R005", "/project/baseline".into(), msg!("diag.missing_baseline", id = a)));
    }
    found
}

fn parse_constraint(it: &Value, path: &str, d: &mut Vec<Diagnostic>) -> (ConstraintType, Option<i64>) {
    let Some(c) = it.get("constraint") else {
        return (ConstraintType::Asap, None);
    };
    let name = c.get("type").and_then(Value::as_str).unwrap_or("");
    let date = c.get("date").and_then(Value::as_str);
    let (kind, finish) = match name {
        "ASAP" => return (ConstraintType::Asap, None),
        "ALAP" => return (ConstraintType::Alap, None),
        "SNET" => (ConstraintType::Snet, false),
        "SNLT" => (ConstraintType::Snlt, false),
        "MSO" => (ConstraintType::Mso, false),
        "FNET" => (ConstraintType::Fnet, true),
        "FNLT" => (ConstraintType::Fnlt, true),
        "MFO" => (ConstraintType::Mfo, true),
        o => {
            d.push(err("HIT-E017", format!("{path}/constraint/type"), msg!("diag.bad_constraint", value = o)));
            return (ConstraintType::Asap, None);
        }
    };
    let at = date.and_then(if finish { finish_instant } else { start_instant });
    if at.is_none() {
        d.push(err("HIT-E017", format!("{path}/constraint/date"), msg!("diag.constraint_needs_date", constraint = name)));
        return (ConstraintType::Asap, None);
    }
    (kind, at)
}

/// Tasks and milestones under an item; for a task, itself.
fn leaves(items: &[Item], id: &str) -> Vec<String> {
    fn walk(items: &[Item], id: &str, depth: usize, out: &mut Vec<String>) {
        match items.iter().find(|i| i.id == id) {
            Some(i) if i.kind != Kind::Summary => out.push(id.to_string()),
            // A circular hierarchy is already an error (HIT-G002); the limit avoids walking it forever.
            Some(_) if depth < 64 => {
                for c in items.iter().filter(|c| c.parent.as_deref() == Some(id)) {
                    walk(items, &c.id, depth + 1, out);
                }
            }
            _ => {}
        }
    }
    let mut out = vec![];
    walk(items, id, 0, &mut out);
    out
}

/// `a` contains `b` in the hierarchy.
fn is_ancestor(items: &[Item], a: &str, b: &str) -> bool {
    let mut cur = items.iter().find(|i| i.id == b).and_then(|i| i.parent.clone());
    let mut guard = 0;
    while let Some(p) = cur {
        if p == a {
            return true;
        }
        guard += 1;
        if guard > items.len() {
            return false;
        }
        cur = items.iter().find(|i| i.id == p).and_then(|i| i.parent.clone());
    }
    false
}

fn check_hierarchy(items: &[Item], d: &mut Vec<Diagnostic>) {
    let parent: BTreeMap<&str, &str> = items
        .iter()
        .filter_map(|i| i.parent.as_deref().map(|p| (i.id.as_str(), p)))
        .collect();
    let mut reported = BTreeSet::new();
    for start in parent.keys() {
        let mut seen = vec![*start];
        let mut cur = *start;
        while let Some(&p) = parent.get(cur) {
            if let Some(pos) = seen.iter().position(|x| *x == p) {
                let mut cycle: Vec<&str> = seen[pos..].to_vec();
                cycle.sort();
                if reported.insert(cycle.join(",")) {
                    d.push(err("HIT-G002", "/items".into(), msg!("diag.hierarchy_cycle", chain = seen[pos..].join(" → "))));
                }
                break;
            }
            seen.push(p);
            cur = p;
        }
    }
}

/// Outline order (row number, §4.12 `row`): each item followed by what it contains, and
/// siblings in file order. A nonexistent parent counts as top level. Row `n` is
/// item `n - 1` of this list. What a circular hierarchy leaves out goes at the end.
pub fn outline_order(doc: &Value) -> Vec<&str> {
    let items: Vec<&Value> = doc.get("items").and_then(Value::as_array).into_iter().flatten().collect();
    let ids: BTreeSet<&str> = items.iter().filter_map(|i| i["id"].as_str()).collect();
    let mut kids: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for it in &items {
        let Some(id) = it["id"].as_str() else { continue };
        let p = it["parent"].as_str().filter(|p| ids.contains(p) && *p != id).unwrap_or("");
        kids.entry(p).or_default().push(id);
    }
    let mut out = Vec::with_capacity(items.len());
    let mut seen = BTreeSet::new();
    // Depth-first walk without recursion (plans with thousands of levels do not exhaust the stack).
    let mut stack: Vec<&str> = kids.get("").map(|v| v.iter().rev().copied().collect()).unwrap_or_default();
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        out.push(id);
        if let Some(k) = kids.get(id) {
            stack.extend(k.iter().rev().copied());
        }
    }
    for it in &items {
        if let Some(id) = it["id"].as_str() {
            if seen.insert(id) {
                out.push(id);
            }
        }
    }
    out
}
