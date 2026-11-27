// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! MSPDI import (MS Project XML). Every conversion reports what was approximated and what was lost.
//! Dates calculated by MS Project are kept in `extensions.msproject` so they can be compared.

use crate::calendar::{civil_from_days, format_instant, parse_instant, weekday, MIN_PER_DAY};
use crate::i18n::{t, Lang, Msg};
use crate::msg;
use roxmltree::{Document, Node};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Maximum range of days expanded when converting a calendar exception.
const MAX_EXCEPTION_DAYS: i64 = 3660;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Approximated,
    Lost,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Approximated => "approximated",
            Level::Lost => "lost",
        }
    }
}

/// A loss or approximation, with all affected items. `key` is the catalog key.
#[derive(Clone, Debug)]
pub struct Note {
    pub code: &'static str,
    pub level: Level,
    pub key: &'static str,
    pub items: Vec<String>,
}

impl Note {
    pub fn message(&self, lang: Lang) -> String {
        Msg::new(self.key).render(lang)
    }
}

/// Conversion report. `lang` is the language of the item labels (`items`).
#[derive(Debug)]
pub struct Report {
    pub lang: Lang,
    pub translated: BTreeMap<&'static str, usize>,
    pub notes: BTreeMap<&'static str, Note>,
}

impl Report {
    pub fn new(lang: Lang) -> Report {
        Report { lang, translated: BTreeMap::new(), notes: BTreeMap::new() }
    }

    pub fn count(&mut self, what: &'static str, n: usize) {
        *self.translated.entry(what).or_default() += n;
    }

    pub fn note(&mut self, code: &'static str, level: Level, key: &'static str, item: String) {
        self.notes
            .entry(code)
            .or_insert_with(|| Note { code, level, key, items: vec![] })
            .items
            .push(item);
    }

    /// Catalog text in the report's language (for labels).
    pub fn t(&self, key: &str) -> String {
        t(self.lang, key)
    }

    pub fn to_json(&self, lang: Lang) -> Value {
        let notes: Vec<Value> = self
            .notes
            .values()
            .map(|n| json!({"code": n.code, "level": n.level.as_str(), "message": n.message(lang), "count": n.items.len(), "items": n.items}))
            .collect();
        json!({"translated": self.translated, "notes": notes})
    }
}

fn child<'a, 'i>(n: Node<'a, 'i>, tag: &str) -> Option<Node<'a, 'i>> {
    n.children().find(|c| c.tag_name().name() == tag)
}

fn children<'a, 'i>(n: Node<'a, 'i>, tag: &'static str) -> impl Iterator<Item = Node<'a, 'i>> {
    n.children().filter(move |c| c.tag_name().name() == tag)
}

fn text<'a>(n: Node<'a, '_>, tag: &str) -> Option<&'a str> {
    child(n, tag).and_then(|c| c.text()).map(str::trim).filter(|s| !s.is_empty())
}

fn int(n: Node, tag: &str) -> Option<i64> {
    text(n, tag)?.parse().ok()
}

fn flag(n: Node, tag: &str) -> bool {
    text(n, tag) == Some("1")
}

/// `2013-08-28T08:00:00` → `2013-08-28T08:00`.
fn instant(s: &str) -> Option<String> {
    let t = s.get(..16)?;
    parse_instant(t)?;
    Some(t.to_string())
}

/// MSPDI duration (`PT160H0M0S`) in whole minutes.
fn xml_duration(s: &str) -> Option<i64> {
    let (neg, s) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s),
    };
    let rest = s.strip_prefix("PT")?;
    let mut total = 0f64;
    let mut num = String::new();
    for c in rest.chars() {
        match c {
            '0'..='9' | '.' => num.push(c),
            'H' | 'M' | 'S' => {
                let v: f64 = num.parse().ok()?;
                total += match c {
                    'H' => v * 60.0,
                    'M' => v,
                    _ => v / 60.0,
                };
                num.clear();
            }
            _ => return None,
        }
    }
    let m = total.round() as i64;
    Some(if neg { -m } else { m })
}

/// Working minutes as a Hitos duration: whole days if it fits the workday; otherwise hours and minutes.
fn hitos_duration(m: i64, minutes_per_day: i64) -> String {
    let sign = if m < 0 { "-" } else { "" };
    let a = m.abs();
    if a == 0 {
        return "P0D".into();
    }
    if minutes_per_day > 0 && a % minutes_per_day == 0 {
        return format!("{sign}P{}D", a / minutes_per_day);
    }
    let (h, mi) = (a / 60, a % 60);
    match (h, mi) {
        (0, _) => format!("{sign}PT{mi}M"),
        (_, 0) => format!("{sign}PT{h}H"),
        _ => format!("{sign}PT{h}H{mi}M"),
    }
}

/// JSON number without decimals when whole: 1, not 1.0.
fn num(f: f64) -> Value {
    if f.fract() == 0.0 && f.abs() < 1e15 { json!(f as i64) } else { json!(f) }
}

fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

struct RawCalendar<'a, 'i> {
    node: Node<'a, 'i>,
    name: String,
    base: Option<i64>,
}

type Shifts = Vec<(i64, i64)>;

/// Resolved calendar: hours for each weekday (index 0 = Monday) and days with an exception
/// (own shifts; empty = non-working).
#[derive(Clone)]
struct Resolved {
    week: [Option<Shifts>; 7],
    days: BTreeMap<i64, Shifts>,
}

const DEFAULT_SHIFT: [(i64, i64); 2] = [(480, 720), (780, 1020)];

/// `08:00:00` → 480; `00:00` as an end time is midnight of the next day.
fn clock(s: &str, end: bool) -> Option<i64> {
    let m = s.get(..2)?.parse::<i64>().ok()? * 60 + s.get(3..5)?.parse::<i64>().ok()?;
    Some(if end && m == 0 { 1440 } else { m })
}

fn working_times(n: Node) -> Shifts {
    let mut v: Shifts = child(n, "WorkingTimes")
        .into_iter()
        .flat_map(|w| children(w, "WorkingTime"))
        .filter_map(|w| Some((clock(text(w, "FromTime")?, false)?, clock(text(w, "ToTime")?, true)?)))
        .filter(|(a, b)| a < b)
        .collect();
    v.sort();
    v
}

fn day_of(s: &str) -> Option<i64> {
    Some(parse_instant(s.get(..10)?)?.0.div_euclid(MIN_PER_DAY))
}

/// A resource calendar with no days or exceptions of its own is its base calendar.
fn has_own_content(n: Node) -> bool {
    let weekdays = child(n, "WeekDays").is_some_and(|w| children(w, "WeekDay").next().is_some());
    let exceptions = child(n, "Exceptions").is_some_and(|w| children(w, "Exception").next().is_some());
    let work_weeks = child(n, "WorkWeeks").is_some_and(|w| children(w, "WorkWeek").next().is_some());
    weekdays || exceptions || work_weeks
}

/// Days of an exception, recurring or not, within its period.
fn exception_days(e: Node, from: i64, to: i64) -> Result<Vec<i64>, Msg> {
    let kind = int(e, "Type").unwrap_or(1);
    let occurrences = int(e, "Occurrences").unwrap_or(1);
    let period = int(e, "Period").unwrap_or(1).max(1);
    if to < from || to - from > MAX_EXCEPTION_DAYS * 5 {
        return Err(msg!("import.period_too_long"));
    }
    let (y0, m0, d0) = civil_from_days(from);
    let months = |d: i64| {
        let (y, m, _) = civil_from_days(d);
        (y - y0) * 12 + (m - m0)
    };
    // Position within the month: 0 = first … 3 = fourth, 4 = last. MonthItem 3..9 = Sunday..Saturday.
    let position_ok = |d: i64| -> Option<bool> {
        let item = int(e, "MonthItem")?;
        let pos = int(e, "MonthPosition")?;
        if !(3..=9).contains(&item) {
            return None;
        }
        let wd = (item - 3 + 6) % 7 + 1;
        if weekday(d) != wd {
            return Some(false);
        }
        let (_, m, day) = civil_from_days(d);
        Some(if pos >= 4 { civil_from_days(d + 7).1 != m } else { (day - 1) / 7 == pos })
    };
    let mut out = vec![];
    for d in from..=to {
        let ok = match kind {
            // Daily. A simple exception (one day or a range) is daily with period 1.
            1 => (d - from) % period == 0,
            // Yearly on the same day: that of the period start.
            2 => {
                let (_, m, day) = civil_from_days(d);
                (m, day) == (m0, d0)
            }
            3 => civil_from_days(d).1 == m0 && position_ok(d).ok_or_else(|| msg!("import.month_position"))?,
            4 => civil_from_days(d).2 == int(e, "MonthDay").unwrap_or(d0) && months(d) % period == 0,
            5 => months(d) % period == 0 && position_ok(d).ok_or_else(|| msg!("import.month_position"))?,
            6 => {
                let mask = int(e, "DaysOfWeek").unwrap_or(0);
                // Bits: 1 = Sunday, 2 = Monday … 64 = Saturday.
                let bit = 1 << (weekday(d) % 7);
                let week = (d - (from - (weekday(from) - 1))).div_euclid(7);
                mask & bit != 0 && week % period == 0
            }
            _ => return Err(msg!("import.recurrence_type")),
        };
        if ok {
            out.push(d);
        }
    }
    if kind != 1 && out.len() as i64 > occurrences.max(1) {
        out.truncate(occurrences as usize);
    }
    Ok(out)
}

fn resolve(uid: i64, raw: &BTreeMap<i64, RawCalendar>, report: &mut Report, depth: usize) -> Resolved {
    let mut r = match raw.get(&uid).and_then(|c| c.base).filter(|_| depth < 8) {
        Some(b) => resolve(b, raw, report, depth + 1),
        None => {
            let mut week: [Option<Shifts>; 7] = Default::default();
            for d in week.iter_mut().take(5) {
                *d = Some(DEFAULT_SHIFT.to_vec());
            }
            Resolved { week, days: BTreeMap::new() }
        }
    };
    let Some(cal) = raw.get(&uid) else { return r };
    let mut legacy = Vec::new();
    for wd in child(cal.node, "WeekDays").into_iter().flat_map(|w| children(w, "WeekDay")) {
        let Some(t) = int(wd, "DayType") else { continue };
        if t == 0 {
            legacy.push(wd);
            continue;
        }
        if !(1..=7).contains(&t) {
            continue;
        }
        // MSPDI: 1 = Sunday … 7 = Saturday. Hitos: 1 = Monday … 7 = Sunday.
        let idx = ((t + 5) % 7) as usize;
        r.week[idx] = if flag(wd, "DayWorking") {
            let w = working_times(wd);
            Some(if w.is_empty() { DEFAULT_SHIFT.to_vec() } else { w })
        } else {
            None
        };
    }
    // Alternative work weeks: each day in the period takes its hours, unless the base already has an exception.
    for ww in child(cal.node, "WorkWeeks").into_iter().flat_map(|w| children(w, "WorkWeek")) {
        let name = text(ww, "Name").map(String::from).unwrap_or_else(|| report.t("import.work_week"));
        let period = child(ww, "TimePeriod").and_then(|p| Some((day_of(text(p, "FromDate")?)?, day_of(text(p, "ToDate")?)?)));
        let Some((a, b)) = period.filter(|(a, b)| b >= a && b - a <= MAX_EXCEPTION_DAYS) else {
            report.note("HIT-X212", Level::Lost, "import.x212", format!("{}: {name}", cal.name));
            continue;
        };
        let mut wk: [Option<Shifts>; 7] = Default::default();
        let mut set = [false; 7];
        for wd in child(ww, "WeekDays").into_iter().flat_map(|w| children(w, "WeekDay")) {
            if let Some(t) = int(wd, "DayType").filter(|t| (1..=7).contains(t)) {
                let i = ((t + 5) % 7) as usize;
                let w = working_times(wd);
                set[i] = true;
                wk[i] = flag(wd, "DayWorking").then(|| if w.is_empty() { DEFAULT_SHIFT.to_vec() } else { w });
            }
        }
        for d in a..=b {
            let i = (weekday(d) - 1) as usize;
            if set[i] {
                r.days.entry(d).or_insert_with(|| wk[i].clone().unwrap_or_default());
            }
        }
        report.count("workWeeks", 1);
    }
    // Since Project 2007 exceptions go in <Exceptions>; those in <WeekDays> are the legacy copy.
    let modern: Vec<Node> = child(cal.node, "Exceptions").into_iter().flat_map(|e| children(e, "Exception")).collect();
    let exceptions = if modern.is_empty() { legacy } else { modern };
    for e in exceptions {
        let period = child(e, "TimePeriod");
        let range = period.and_then(|p| Some((day_of(text(p, "FromDate")?)?, day_of(text(p, "ToDate")?)?)));
        let Some((from, to)) = range else { continue };
        let name = text(e, "Name").map_or_else(|| day_text(from), String::from);
        let days = match exception_days(e, from, to) {
            Ok(d) => d,
            Err(why) => {
                let why = why.render(report.lang);
                report.note("HIT-X207", Level::Lost, "import.x207", format!("{}: {name} ({why})", cal.name));
                continue;
            }
        };
        let shifts = if flag(e, "DayWorking") {
            let w = working_times(e);
            if w.is_empty() { DEFAULT_SHIFT.to_vec() } else { w }
        } else {
            vec![]
        };
        for d in days {
            r.days.insert(d, shifts.clone());
        }
    }
    r
}

fn shift_text(s: &Shifts) -> Vec<String> {
    let f = |m: i64| format!("{:02}:{:02}", m / 60, m % 60);
    s.iter().map(|(a, b)| format!("{}-{}", f(*a), f(*b))).collect()
}

fn day_text(d: i64) -> String {
    format_instant(d * MIN_PER_DAY)[..10].to_string()
}

/// Converts the resolved calendar to Hitos format: the most frequent hours in `shifts`, the
/// days that differ in `week`, non-working days in `holidays` and days with their own hours in `exceptions`.
/// Also returns the minutes of the longest workday, which is how the engine reads "1 day".
fn calendar_json(id: &str, name: &str, r: &Resolved, report: &mut Report) -> (Value, i64) {
    let mut freq: BTreeMap<&Shifts, usize> = BTreeMap::new();
    for d in r.week.iter().flatten() {
        *freq.entry(d).or_default() += 1;
    }
    let shifts = freq.iter().max_by_key(|(_, n)| **n).map(|(s, _)| (*s).clone()).unwrap_or_else(|| DEFAULT_SHIFT.to_vec());
    let workdays: Vec<i64> = (0..7).filter(|i| r.week[*i].is_some()).map(|i| i as i64 + 1).collect();
    let mut week = Map::new();
    for (i, d) in r.week.iter().enumerate() {
        if let Some(s) = d.as_ref().filter(|s| **s != shifts) {
            week.insert((i + 1).to_string(), json!(shift_text(s)));
        }
    }
    let normal = |d: i64| r.week[(weekday(d) - 1) as usize].clone().unwrap_or_default();
    let mut holidays = vec![];
    let mut exceptions: Vec<Value> = vec![];
    let mut run: Option<(i64, i64, &Shifts)> = None;
    let flush = |run: &mut Option<(i64, i64, &Shifts)>, out: &mut Vec<Value>| {
        if let Some((a, b, s)) = run.take() {
            out.push(if a == b {
                json!({"date": day_text(a), "shifts": shift_text(s)})
            } else {
                json!({"from": day_text(a), "to": day_text(b), "shifts": shift_text(s)})
            });
        }
    };
    for (d, s) in &r.days {
        if *s == normal(*d) {
            continue;
        }
        if s.is_empty() {
            holidays.push(day_text(*d));
            continue;
        }
        match &mut run {
            Some((_, b, rs)) if *b + 1 == *d && *rs == s => *b = *d,
            _ => {
                flush(&mut run, &mut exceptions);
                run = Some((*d, *d, s));
            }
        }
    }
    flush(&mut run, &mut exceptions);
    report.count("holidays", holidays.len());
    report.count("calendarExceptions", exceptions.len());
    let minutes_per_day = r.week.iter().flatten().map(|s| s.iter().map(|(a, b)| b - a).sum::<i64>()).max().unwrap_or(0);
    let mut c = json!({"id": id, "name": name, "workdays": workdays, "shifts": shift_text(&shifts)});
    if !week.is_empty() {
        c["week"] = Value::Object(week);
    }
    c["holidays"] = json!(holidays);
    if !exceptions.is_empty() {
        c["exceptions"] = json!(exceptions);
    }
    (c, minutes_per_day)
}

fn constraint(code: i64) -> Option<&'static str> {
    Some(match code {
        1 => "ALAP",
        2 => "MSO",
        3 => "MFO",
        4 => "SNET",
        5 => "SNLT",
        6 => "FNET",
        7 => "FNLT",
        _ => return None,
    })
}

fn link_type(code: i64) -> &'static str {
    match code {
        0 => "FF",
        2 => "SF",
        3 => "SS",
        _ => "FS",
    }
}

/// Imports an MSPDI document. Returns the Hitos document and the conversion report.
/// `lang` is the language of the report and of generated names (baselines).
pub fn import_mspdi(xml: &str, lang: Lang) -> Result<(Value, Report), Msg> {
    let doc = Document::parse(xml).map_err(|e| msg!("import.bad_xml", error = e))?;
    let root = doc.root_element();
    if root.tag_name().name() != "Project" {
        return Err(msg!("import.not_mspdi"));
    }
    let mut report = Report::new(lang);

    let raw: BTreeMap<i64, RawCalendar> = child(root, "Calendars")
        .into_iter()
        .flat_map(|c| children(c, "Calendar"))
        .filter_map(|c| {
            let uid = int(c, "UID")?;
            let name = text(c, "Name").unwrap_or("Calendario").to_string();
            Some((uid, RawCalendar { node: c, name, base: int(c, "BaseCalendarUID").filter(|b| *b >= 0) }))
        })
        .collect();
    let project_cal = int(root, "CalendarUID").filter(|u| raw.contains_key(u));
    let tasks: Vec<Node> = child(root, "Tasks").into_iter().flat_map(|t| children(t, "Task")).collect();

    let resource_nodes: Vec<Node> = child(root, "Resources")
        .into_iter()
        .flat_map(|r| children(r, "Resource"))
        .filter(|r| int(*r, "UID").is_some_and(|u| u > 0) && !flag(*r, "IsNull") && text(*r, "Name").is_some())
        .collect();
    // MS Project gives each resource a derived calendar; if nothing changes, it is the base.
    let canonical = |mut uid: i64| {
        for _ in 0..8 {
            match raw.get(&uid) {
                Some(c) if !has_own_content(c.node) => match c.base.filter(|b| raw.contains_key(b)) {
                    Some(b) => uid = b,
                    None => break,
                },
                _ => break,
            }
        }
        uid
    };
    let resource_cal: BTreeMap<i64, i64> = resource_nodes
        .iter()
        .filter(|r| int(**r, "Type").unwrap_or(1) == 1)
        .filter_map(|r| Some((int(*r, "UID")?, canonical(int(*r, "CalendarUID").filter(|u| raw.contains_key(u))?))))
        .collect();
    let mut used: BTreeSet<i64> = project_cal.into_iter().collect();
    used.extend(tasks.iter().filter_map(|t| int(*t, "CalendarUID")).filter(|u| raw.contains_key(u)));
    used.extend(resource_cal.values().copied());
    let mut cal_ids: BTreeMap<i64, String> = BTreeMap::new();
    let mut cal_mpd: BTreeMap<i64, i64> = BTreeMap::new();
    let mut calendars = Vec::new();
    for uid in &used {
        let c = &raw[uid];
        let mut id = slug(&c.name);
        if id.is_empty() || cal_ids.values().any(|v| *v == id) {
            id = format!("cal-{uid}");
        }
        let resolved = resolve(*uid, &raw, &mut report, 0);
        let (v, mpd) = calendar_json(&id, &c.name, &resolved, &mut report);
        calendars.push(v);
        cal_mpd.insert(*uid, mpd);
        cal_ids.insert(*uid, id);
    }
    report.count("calendars", calendars.len());
    let default_mpd = project_cal.and_then(|u| cal_mpd.get(&u).copied()).unwrap_or(480);

    let mut project = Map::new();
    project.insert("id".into(), json!(text(root, "GUID").map_or("msproject".into(), |g| g.to_lowercase())));
    project.insert("name".into(), json!(text(root, "Title").or(text(root, "Name")).unwrap_or(&t(lang, "import.default_name"))));
    let start = text(root, "StartDate").and_then(instant).ok_or_else(|| msg!("import.no_start"))?;
    project.insert("start".into(), json!(start));
    if let Some(u) = project_cal {
        project.insert("calendar".into(), json!(cal_ids[&u]));
    }
    if let Some(s) = text(root, "StatusDate").and_then(instant) {
        project.insert("statusDate".into(), json!(s));
    }
    if let Some(c) = text(root, "CurrencyCode") {
        project.insert("currency".into(), json!(c));
    }
    if text(root, "ScheduleFromStart") == Some("0") {
        report.note("HIT-X210", Level::Lost, "import.x210", report.t("word.project"));
    }

    // First pass: which tasks are imported and of what type.
    let mut kinds: BTreeMap<i64, &'static str> = BTreeMap::new();
    let mut names: BTreeMap<i64, String> = BTreeMap::new();
    for t in &tasks {
        let (Some(uid), Some(level)) = (int(*t, "UID"), int(*t, "OutlineLevel")) else { continue };
        let name = text(*t, "Name").unwrap_or("").to_string();
        if level == 0 || flag(*t, "IsNull") {
            continue;
        }
        if text(*t, "Active") == Some("0") {
            report.note("HIT-X205", Level::Lost, "import.x205", format!("T{uid} {name}"));
            continue;
        }
        let kind = if flag(*t, "Summary") {
            "summary"
        } else if flag(*t, "Milestone") && xml_duration(text(*t, "Duration").unwrap_or("PT0H")).unwrap_or(0) == 0 {
            "milestone"
        } else {
            if flag(*t, "Milestone") {
                report.note("HIT-X103", Level::Approximated, "import.x103", format!("T{uid} {name}"));
            }
            "task"
        };
        kinds.insert(uid, kind);
        names.insert(uid, name);
    }

    // Resources: work (1), material (0) and cost (2). MSPDI amounts are in cents and rates per hour.
    let mut resources = Vec::new();
    let mut res_ids: BTreeMap<i64, (String, &'static str)> = BTreeMap::new();
    let mut taken: BTreeSet<String> = BTreeSet::new();
    for r in &resource_nodes {
        let uid = int(*r, "UID").unwrap_or(0);
        let name = text(*r, "Name").unwrap_or("").to_string();
        let id = crate::matching::resource_id(&name, &|c| taken.contains(c));
        taken.insert(id.clone());
        let rtype = match int(*r, "Type").unwrap_or(1) {
            0 => "material",
            2 => "cost",
            _ => "work",
        };
        let mut v = Map::new();
        v.insert("id".into(), json!(id));
        v.insert("name".into(), json!(name));
        v.insert("type".into(), json!(rtype));
        v.insert("kind".into(), json!("internal"));
        if let Some(e) = text(*r, "EmailAddress") {
            v.insert("email".into(), json!(e));
        }
        if let Some(c) = text(*r, "Code") {
            v.insert("code".into(), json!(c));
        }
        if let Some(g) = text(*r, "Group") {
            v.insert("group".into(), json!(g));
        }
        if rtype == "material" {
            if let Some(l) = text(*r, "MaterialLabel") {
                v.insert("unit".into(), json!(l));
            }
        }
        if let Some(c) = resource_cal.get(&uid).and_then(|u| cal_ids.get(u)) {
            v.insert("calendar".into(), json!(c));
        }
        if rtype == "work" {
            let max = text(*r, "MaxUnits").and_then(|s| s.parse::<f64>().ok()).unwrap_or(1.0);
            if max > 0.0 && max != 1.0 {
                v.insert("maxUnits".into(), num(max));
            }
        }
        let money = |n: Node, tag: &str| text(n, tag).and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
        let rate = |n: Node, from: Option<String>| {
            let (std, ot, per_use) = (money(n, "StandardRate"), money(n, "OvertimeRate"), money(n, "CostPerUse") / 100.0);
            let mut x = Map::new();
            if let Some(f) = from {
                x.insert("from".into(), json!(f));
            }
            if rtype == "material" {
                x.insert("perUnit".into(), num(std));
            } else if rtype == "work" {
                x.insert("hour".into(), num(std));
                if ot != 0.0 {
                    x.insert("overtime".into(), num(ot));
                }
            }
            if per_use != 0.0 {
                x.insert("perUse".into(), num(per_use));
            }
            x
        };
        // Rate table A: one entry per price change with its date.
        let table: Vec<Map<String, Value>> = child(*r, "Rates")
            .into_iter()
            .flat_map(|x| children(x, "Rate"))
            .filter(|x| int(*x, "RateTable").unwrap_or(0) == 0)
            .map(|x| rate(x, text(x, "RatesFrom").and_then(instant).filter(|f| f.as_str() > "1984-01-02").map(|f| f[..10].to_string())))
            .collect();
        let rates: Vec<Map<String, Value>> = if table.len() > 1 { table } else { vec![rate(*r, None)] };
        let rates: Vec<Map<String, Value>> = rates.into_iter().filter(|x| x.iter().any(|(k, v)| k != "from" && v.as_f64() != Some(0.0))).collect();
        if rtype != "cost" && !rates.is_empty() {
            v.insert("rates".into(), json!(rates));
        }
        // Accrual: 1 start, 2 end, 3 prorated (the default, not written).
        match int(*r, "AccrueAt") {
            Some(1) => v.insert("accrue".into(), json!("start")),
            Some(2) => v.insert("accrue".into(), json!("end")),
            _ => None,
        };
        // Availability by periods. In MS Project, anything not covered by a period is 0 %: start with 0 without dates.
        let periods: Vec<Value> = child(*r, "AvailabilityPeriods")
            .into_iter()
            .flat_map(|a| children(a, "AvailabilityPeriod"))
            .filter_map(|p| {
                let units = text(p, "AvailableUnits").and_then(|s| s.parse::<f64>().ok())?;
                let mut v = json!({"units": num(units)});
                if let Some(f) = text(p, "AvailableFrom").and_then(instant).filter(|f| f.as_str() > "1984-01-02") {
                    v["from"] = json!(f[..10]);
                }
                if let Some(t) = text(p, "AvailableTo").and_then(instant).filter(|t| t.as_str() < "2049-12-31") {
                    v["to"] = json!(t[..10]);
                }
                Some(v)
            })
            .collect();
        if rtype == "work" && periods.iter().any(|p| p.get("from").is_some() || p.get("to").is_some()) {
            let mut a = vec![json!({"units": 0})];
            a.extend(periods);
            v.insert("availability".into(), json!(a));
        }
        v.insert("extensions".into(), json!({"msproject": {"uid": uid}}));
        res_ids.insert(uid, (id, rtype));
        resources.push(Value::Object(v));
    }
    report.count("resources", resources.len());

    let mut assignments = Vec::new();
    let mut assigned: BTreeSet<(i64, i64)> = BTreeSet::new();
    for a in child(root, "Assignments").into_iter().flat_map(|a| children(a, "Assignment")) {
        let (Some(task), Some(res)) = (int(a, "TaskUID"), int(a, "ResourceUID")) else { continue };
        let Some((rid, rtype)) = res_ids.get(&res) else { continue };
        let what = format!("T{task} ← {rid}");
        if !kinds.contains_key(&task) {
            continue;
        }
        if !assigned.insert((task, res)) {
            continue;
        }
        let mut v = json!({"task": format!("T{task}"), "resource": rid});
        let units = text(a, "Units").and_then(|s| s.parse::<f64>().ok());
        match *rtype {
            // A material's work is its quantity, stored as hours.
            "material" => {
                let q = text(a, "Work").and_then(xml_duration).map(|m| m as f64 / 60.0).or(units).unwrap_or(0.0);
                v["quantity"] = num(q);
            }
            "cost" => v["amount"] = num(text(a, "Cost").and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0) / 100.0),
            _ => v["units"] = num(units.filter(|u| *u > 0.0).unwrap_or(1.0)),
        }
        // Overtime and actual work of a person, in hours (only when there is some).
        if *rtype == "work" {
            for (tag, key) in [("OvertimeWork", "overtimeWork"), ("ActualWork", "actualWork")] {
                if let Some(m) = text(a, tag).and_then(xml_duration).filter(|m| *m > 0) {
                    v[key] = num(m as f64 / 60.0);
                }
            }
        }
        if int(a, "WorkContour").is_some_and(|c| c != 0) {
            report.note("HIT-X214", Level::Approximated, "import.x214", what.clone());
        }
        assignments.push(v);
    }
    report.count("assignments", assignments.len());

    let mut items = Vec::new();
    let mut links = Vec::new();
    let mut parents: BTreeMap<String, String> = BTreeMap::new();
    let mut baselines: BTreeMap<i64, Map<String, Value>> = BTreeMap::new();
    let mut stack: Vec<(i64, String)> = Vec::new();
    for t in &tasks {
        let Some(uid) = int(*t, "UID") else { continue };
        let Some(&kind) = kinds.get(&uid) else { continue };
        let id = format!("T{uid}");
        let level = int(*t, "OutlineLevel").unwrap_or(1);
        while stack.last().is_some_and(|(l, _)| *l >= level) {
            stack.pop();
        }
        let label = format!("{id} {}", names[&uid]);
        let mut it = Map::new();
        it.insert("id".into(), json!(id));
        it.insert("type".into(), json!(kind));
        it.insert("name".into(), json!(names[&uid]));
        if let Some((_, p)) = stack.last() {
            it.insert("parent".into(), json!(p));
            parents.insert(id.clone(), p.clone());
        }
        if kind == "summary" {
            stack.push((level, id.clone()));
        }
        let cal_uid = int(*t, "CalendarUID").filter(|u| cal_ids.contains_key(u));
        if let Some(u) = cal_uid {
            it.insert("calendar".into(), json!(cal_ids[&u]));
        }
        let mpd = cal_uid.and_then(|u| cal_mpd.get(&u).copied()).unwrap_or(default_mpd);
        if kind == "task" {
            let m = text(*t, "Duration").and_then(xml_duration).unwrap_or(0);
            it.insert("duration".into(), json!(hitos_duration(m, mpd)));
            if matches!(int(*t, "DurationFormat"), Some(4 | 6 | 8 | 10 | 12 | 20)) {
                report.note("HIT-X106", Level::Approximated, "import.x106", label.clone());
            }
        }
        if flag(*t, "Manual") {
            report.note("HIT-X102", Level::Approximated, "import.x102", label.clone());
        }
        if let Some(c) = int(*t, "ConstraintType").and_then(constraint) {
            if kind == "summary" {
                report.note("HIT-X208", Level::Lost, "import.x208", label.clone());
            } else {
                let mut con = json!({"type": c});
                if c != "ALAP" {
                    match text(*t, "ConstraintDate").and_then(instant) {
                        Some(d) => con["date"] = json!(d),
                        None => con = json!(null),
                    }
                }
                if !con.is_null() {
                    it.insert("constraint".into(), con);
                }
            }
        }
        if let Some(d) = text(*t, "Deadline").and_then(instant) {
            it.insert("deadline".into(), json!(d));
        }
        if kind != "summary" {
            // Leveling delay: tenths of a minute, elapsed as in `levelingDelay` (§7.13).
            if let Some(v) = int(*t, "LevelingDelay").filter(|v| *v > 0) {
                if !matches!(int(*t, "LevelingDelayFormat"), None | Some(4 | 6 | 8 | 10 | 12 | 20)) {
                    report.note("HIT-X107", Level::Approximated, "import.x107", label.clone());
                }
                it.insert("levelingDelay".into(), json!(crate::edit::minutes_iso((v + 5) / 10, MIN_PER_DAY)));
            }
            if let Some(d) = text(*t, "ActualStart").and_then(instant) {
                it.insert("actualStart".into(), json!(d));
            }
            if let Some(d) = text(*t, "ActualFinish").and_then(instant) {
                it.insert("actualFinish".into(), json!(d));
            }
            if let Some(p) = int(*t, "PercentComplete").filter(|p| *p > 0) {
                it.insert("percentComplete".into(), json!(p));
            }
            if let Some(c) = text(*t, "FixedCost").and_then(|s| s.parse::<f64>().ok()).filter(|c| *c != 0.0) {
                it.insert("fixedCost".into(), num(c / 100.0));
                match int(*t, "FixedCostAccrual") {
                    Some(1) => it.insert("fixedCostAccrual".into(), json!("start")),
                    Some(2) => it.insert("fixedCostAccrual".into(), json!("end")),
                    _ => None,
                };
            }
            if flag(*t, "IgnoreResourceCalendar") {
                it.insert("useResourceCalendars".into(), json!(false));
            }
        } else if text(*t, "FixedCost").and_then(|s| s.parse::<f64>().ok()).is_some_and(|c| c != 0.0) {
            report.note("HIT-X215", Level::Lost, "import.x215", label.clone());
        }
        for b in children(*t, "Baseline") {
            let (Some(n), Some(bs), Some(bf)) = (int(b, "Number"), text(b, "Start").and_then(instant), text(b, "Finish").and_then(instant)) else { continue };
            let mut e = json!({"start": bs, "finish": bf});
            if kind == "task" {
                if let Some(m) = text(b, "Duration").and_then(xml_duration) {
                    e["duration"] = json!(hitos_duration(m, mpd));
                }
            }
            if let Some(c) = text(b, "Cost").and_then(|s| s.parse::<f64>().ok()).filter(|c| *c != 0.0) {
                e["cost"] = num(c / 100.0);
            }
            baselines.entry(n).or_default().insert(id.clone(), e);
        }
        let mut msp = Map::new();
        msp.insert("uid".into(), json!(uid));
        if let Some(v) = int(*t, "ID") {
            msp.insert("id".into(), json!(v));
        }
        if let Some(v) = text(*t, "WBS") {
            msp.insert("wbs".into(), json!(v));
        }
        for (k, tag) in [("start", "Start"), ("finish", "Finish")] {
            if let Some(v) = text(*t, tag).and_then(instant) {
                msp.insert(k.into(), json!(v));
            }
        }
        if let Some(v) = int(*t, "TotalSlack") {
            msp.insert("totalSlackMinutes".into(), json!(v / 10));
        }
        it.insert("extensions".into(), json!({"msproject": msp}));
        report.count(match kind {
            "summary" => "summaries",
            "milestone" => "milestones",
            _ => "tasks",
        }, 1);
        items.push(Value::Object(it));

        for l in children(*t, "PredecessorLink") {
            let Some(pred) = int(l, "PredecessorUID") else { continue };
            let what = format!("T{pred} → {id}");
            if flag(l, "CrossProject") {
                report.note("HIT-X204", Level::Lost, "import.x204", what);
                continue;
            }
            if !kinds.contains_key(&pred) {
                report.note("HIT-X203", Level::Lost, "import.x203", what);
                continue;
            }
            let mut link = Map::new();
            link.insert("from".into(), json!(format!("T{pred}")));
            link.insert("to".into(), json!(id));
            link.insert("type".into(), json!(link_type(int(l, "Type").unwrap_or(1))));
            let raw_lag = int(l, "LinkLag").unwrap_or(0);
            let format = int(l, "LagFormat").unwrap_or(7);
            if raw_lag != 0 {
                if matches!(format, 19 | 20 | 51 | 52) {
                    // MSPDI stores a percentage lag as the percentage itself.
                    link.insert("lag".into(), json!(format!("{raw_lag}%")));
                } else {
                    link.insert("lag".into(), json!(hitos_duration((raw_lag as f64 / 10.0).round() as i64, mpd)));
                }
                if matches!(format, 4 | 6 | 8 | 10 | 12 | 20 | 36 | 38 | 40 | 42 | 44 | 52) {
                    report.note("HIT-X105", Level::Approximated, "import.x105", what);
                }
            }
            links.push(Value::Object(link));
        }
    }
    // A summary task may be linked to other tasks, but not to those it contains.
    let inside = |a: &str, b: &str| {
        let mut cur = parents.get(b);
        while let Some(p) = cur {
            if p == a {
                return true;
            }
            cur = parents.get(p);
        }
        false
    };
    links.retain(|l| {
        let (f, t) = (l["from"].as_str().unwrap_or(""), l["to"].as_str().unwrap_or(""));
        let ok = !inside(f, t) && !inside(t, f);
        if !ok {
            report.note("HIT-X209", Level::Lost, "import.x209", format!("{f} → {t}"));
        }
        ok
    });
    report.count("links", links.len());
    report.count("baselines", baselines.len());
    let baselines: Vec<Value> = baselines
        .into_iter()
        .map(|(n, items)| {
            let name = if n == 0 { t(lang, "word.baseline") } else { format!("{} {n}", t(lang, "word.baseline")) };
            json!({"id": format!("BL{n}"), "name": name, "items": items})
        })
        .collect();
    if baselines.iter().any(|b| b["id"] == "BL0") {
        project.insert("baseline".into(), json!("BL0"));
    }

    let mut ext = Map::new();
    if let Some(v) = int(root, "SaveVersion") {
        ext.insert("saveVersion".into(), json!(v));
    }
    if let Some(v) = text(root, "FinishDate").and_then(instant) {
        ext.insert("finish".into(), json!(v));
    }

    let mut out = Map::new();
    out.insert("hitos".into(), json!("0.1"));
    out.insert("project".into(), Value::Object(project));
    out.insert("calendars".into(), json!(calendars));
    out.insert("items".into(), json!(items));
    out.insert("links".into(), json!(links));
    if !resources.is_empty() {
        out.insert("resources".into(), json!(resources));
    }
    if !assignments.is_empty() {
        out.insert("assignments".into(), json!(assignments));
    }
    if !baselines.is_empty() {
        out.insert("baselines".into(), json!(baselines));
    }
    out.insert("extensions".into(), json!({"msproject": ext}));
    Ok((Value::Object(out), report))
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0"?>
<Project xmlns="http://schemas.microsoft.com/project">
  <Title>Prueba</Title><StartDate>2027-01-04T08:00:00</StartDate><CalendarUID>1</CalendarUID>
  <Calendars><Calendar><UID>1</UID><Name>Standard</Name><IsBaseCalendar>1</IsBaseCalendar><BaseCalendarUID>-1</BaseCalendarUID>
    <WeekDays>
      <WeekDay><DayType>1</DayType><DayWorking>0</DayWorking></WeekDay>
      <WeekDay><DayType>7</DayType><DayWorking>0</DayWorking></WeekDay>
    </WeekDays>
    <Exceptions><Exception><TimePeriod><FromDate>2027-01-06T00:00:00</FromDate><ToDate>2027-01-06T23:59:00</ToDate></TimePeriod>
      <Occurrences>1</Occurrences><Type>1</Type><DayWorking>0</DayWorking><Name>Reyes</Name></Exception></Exceptions>
  </Calendar></Calendars>
  <Tasks>
    <Task><UID>0</UID><OutlineLevel>0</OutlineLevel><Summary>1</Summary></Task>
    <Task><UID>1</UID><ID>1</ID><Name>Fase</Name><OutlineLevel>1</OutlineLevel><Summary>1</Summary><Duration>PT24H0M0S</Duration></Task>
    <Task><UID>2</UID><ID>2</ID><Name>A</Name><OutlineLevel>2</OutlineLevel><Duration>PT16H0M0S</Duration>
      <Start>2027-01-04T08:00:00</Start><Finish>2027-01-05T17:00:00</Finish></Task>
    <Task><UID>3</UID><ID>3</ID><Name>B</Name><OutlineLevel>2</OutlineLevel><Duration>PT4H0M0S</Duration>
      <ConstraintType>4</ConstraintType><ConstraintDate>2027-01-05T08:00:00</ConstraintDate>
      <PredecessorLink><PredecessorUID>2</PredecessorUID><Type>3</Type><LinkLag>4800</LinkLag><LagFormat>7</LagFormat></PredecessorLink>
      <PredecessorLink><PredecessorUID>1</PredecessorUID><Type>1</Type></PredecessorLink></Task>
    <Task><UID>4</UID><ID>4</ID><Name>Fin</Name><OutlineLevel>1</OutlineLevel><Milestone>1</Milestone><Duration>PT0H0M0S</Duration>
      <PredecessorLink><PredecessorUID>3</PredecessorUID><Type>1</Type><LinkLag>-50</LinkLag><LagFormat>19</LagFormat></PredecessorLink></Task>
  </Tasks>
</Project>"#;

    #[test]
    fn importa_estructura_calendario_y_relaciones() {
        let (doc, report) = import_mspdi(XML, Lang::Es).unwrap();
        assert_eq!(doc["project"]["calendar"], "standard");
        assert_eq!(doc["calendars"][0]["workdays"], json!([1, 2, 3, 4, 5]));
        assert_eq!(doc["calendars"][0]["shifts"], json!(["08:00-12:00", "13:00-17:00"]));
        assert_eq!(doc["calendars"][0]["holidays"], json!(["2027-01-06"]));
        let items = doc["items"].as_array().unwrap();
        assert_eq!(items.len(), 4);
        assert_eq!(items[1]["parent"], "T1");
        assert_eq!(items[1]["duration"], "P2D");
        assert_eq!(items[2]["duration"], "PT4H");
        assert_eq!(items[2]["constraint"], json!({"type": "SNET", "date": "2027-01-05T08:00"}));
        assert!(items[3].get("parent").is_none());
        assert_eq!(items[3]["type"], "milestone");
        assert_eq!(items[1]["extensions"]["msproject"]["finish"], "2027-01-05T17:00");
        let links = doc["links"].as_array().unwrap();
        assert_eq!(links[0], json!({"from": "T2", "to": "T3", "type": "SS", "lag": "P1D"}));
        assert_eq!(links[1], json!({"from": "T3", "to": "T4", "type": "FS", "lag": "-50%"}));
        assert_eq!(report.notes["HIT-X209"].items, vec!["T1 → T3"]);
    }

    #[test]
    fn el_resultado_se_puede_programar() {
        let (doc, _) = import_mspdi(XML, Lang::Es).unwrap();
        let (out, d) = crate::schedule_document(&doc, crate::Options::default()).unwrap();
        assert!(!d.iter().any(|x| x.is_error()));
        // B: SS + 1 day from A (Monday 4) → Tuesday 5; the holiday on the 6th doesn't affect it, lasts 4 h.
        assert_eq!(out["computed"]["items"]["T3"]["start"], "2027-01-05T08:00");
    }

    const XML2: &str = r#"<?xml version="1.0"?>
<Project xmlns="http://schemas.microsoft.com/project">
  <Title>Calendarios</Title><StartDate>2027-01-04T08:00:00</StartDate><CalendarUID>1</CalendarUID>
  <Calendars>
    <Calendar><UID>1</UID><Name>Standard</Name><IsBaseCalendar>1</IsBaseCalendar><BaseCalendarUID>-1</BaseCalendarUID>
      <WeekDays>
        <WeekDay><DayType>1</DayType><DayWorking>0</DayWorking></WeekDay>
        <WeekDay><DayType>6</DayType><DayWorking>1</DayWorking><WorkingTimes><WorkingTime><FromTime>08:00:00</FromTime><ToTime>14:00:00</ToTime></WorkingTime></WorkingTimes></WeekDay>
        <WeekDay><DayType>7</DayType><DayWorking>0</DayWorking></WeekDay>
      </WeekDays>
      <Exceptions>
        <Exception><TimePeriod><FromDate>2027-01-05T00:00:00</FromDate><ToDate>2027-01-05T23:59:00</ToDate></TimePeriod><Occurrences>1</Occurrences><Type>1</Type><DayWorking>1</DayWorking>
          <WorkingTimes><WorkingTime><FromTime>08:00:00</FromTime><ToTime>12:00:00</ToTime></WorkingTime></WorkingTimes></Exception>
        <Exception><TimePeriod><FromDate>2027-01-09T00:00:00</FromDate><ToDate>2027-01-09T23:59:00</ToDate></TimePeriod><Occurrences>1</Occurrences><Type>1</Type><DayWorking>1</DayWorking>
          <WorkingTimes><WorkingTime><FromTime>09:00:00</FromTime><ToTime>13:00:00</ToTime></WorkingTime></WorkingTimes></Exception>
        <Exception><TimePeriod><FromDate>2027-01-06T00:00:00</FromDate><ToDate>2029-01-06T23:59:00</ToDate></TimePeriod><Occurrences>3</Occurrences><Name>Reyes</Name><Type>2</Type><DayWorking>0</DayWorking></Exception>
      </Exceptions>
    </Calendar>
    <Calendar><UID>2</UID><Name>Ana</Name><IsBaseCalendar>0</IsBaseCalendar><BaseCalendarUID>1</BaseCalendarUID></Calendar>
    <Calendar><UID>3</UID><Name>Luis</Name><IsBaseCalendar>0</IsBaseCalendar><BaseCalendarUID>1</BaseCalendarUID>
      <Exceptions><Exception><TimePeriod><FromDate>2027-01-07T00:00:00</FromDate><ToDate>2027-01-07T23:59:00</ToDate></TimePeriod><Occurrences>1</Occurrences><Type>1</Type><DayWorking>0</DayWorking></Exception></Exceptions>
    </Calendar>
  </Calendars>
  <Tasks>
    <Task><UID>1</UID><ID>1</ID><Name>A</Name><OutlineLevel>1</OutlineLevel><Duration>PT32H0M0S</Duration><FixedCost>12345</FixedCost></Task>
    <Task><UID>2</UID><ID>2</ID><Name>B</Name><OutlineLevel>1</OutlineLevel><Duration>PT8H0M0S</Duration>
      <PredecessorLink><PredecessorUID>1</PredecessorUID><Type>1</Type></PredecessorLink></Task>
  </Tasks>
  <Resources>
    <Resource><UID>0</UID><ID>0</ID><Type>1</Type><IsNull>0</IsNull></Resource>
    <Resource><UID>1</UID><ID>1</ID><Name>Ana</Name><Type>1</Type><EmailAddress>ana@x.com</EmailAddress><MaxUnits>1</MaxUnits><StandardRate>40</StandardRate><CostPerUse>1000</CostPerUse><CalendarUID>2</CalendarUID></Resource>
    <Resource><UID>2</UID><ID>2</ID><Name>Luis</Name><Type>1</Type><MaxUnits>0.5</MaxUnits><CalendarUID>3</CalendarUID></Resource>
    <Resource><UID>3</UID><ID>3</ID><Name>Hormigón</Name><Type>0</Type><MaterialLabel>m3</MaterialLabel><StandardRate>92</StandardRate></Resource>
    <Resource><UID>4</UID><ID>4</ID><Name>Viaje</Name><Type>2</Type></Resource>
  </Resources>
  <Assignments>
    <Assignment><UID>1</UID><TaskUID>1</TaskUID><ResourceUID>1</ResourceUID><Units>1</Units></Assignment>
    <Assignment><UID>2</UID><TaskUID>1</TaskUID><ResourceUID>3</ResourceUID><Units>38</Units><Work>PT38H0M0S</Work></Assignment>
    <Assignment><UID>3</UID><TaskUID>1</TaskUID><ResourceUID>4</ResourceUID><Cost>50000</Cost></Assignment>
    <Assignment><UID>4</UID><TaskUID>2</TaskUID><ResourceUID>2</ResourceUID><Units>0.5</Units></Assignment>
    <Assignment><UID>5</UID><TaskUID>2</TaskUID><ResourceUID>-65535</ResourceUID><Units>1</Units></Assignment>
  </Assignments>
</Project>"#;

    #[test]
    fn calendarios_completos_recursos_y_asignaciones() {
        let (doc, report) = import_mspdi(XML2, Lang::Es).unwrap();
        assert!(!report.notes.contains_key("HIT-X101") && !report.notes.contains_key("HIT-X202") && !report.notes.contains_key("HIT-X207"));
        let c = &doc["calendars"][0];
        assert_eq!(c["week"], json!({"5": ["08:00-14:00"]}));
        assert_eq!(c["holidays"], json!(["2027-01-06", "2028-01-06"]));
        assert_eq!(c["exceptions"], json!([{"date": "2027-01-05", "shifts": ["08:00-12:00"]}, {"date": "2027-01-09", "shifts": ["09:00-13:00"]}]));
        // Ana changes nothing in her calendar: uses the base. Luis has his own.
        let r = doc["resources"].as_array().unwrap();
        assert_eq!(r.len(), 4);
        assert_eq!(r[0]["calendar"], "standard");
        assert_eq!(r[0]["rates"], json!([{"hour": 40, "perUse": 10}]));
        assert_eq!(r[0]["email"], "ana@x.com");
        assert_eq!(r[1]["calendar"], "luis");
        assert_eq!(r[1]["maxUnits"], json!(0.5));
        assert_eq!(r[2]["id"], "R-hormigon");
        assert_eq!(r[2]["rates"], json!([{"perUnit": 92}]));
        assert_eq!(r[3]["type"], "cost");
        let a = doc["assignments"].as_array().unwrap();
        assert_eq!(a.len(), 4);
        assert_eq!(a[1], json!({"task": "T1", "resource": "R-hormigon", "quantity": 38}));
        assert_eq!(a[2], json!({"task": "T1", "resource": "R-viaje", "amount": 500}));
        assert_eq!(doc["items"][0]["fixedCost"], json!(123.45));
        let (out, _) = crate::schedule_document(&doc, crate::Options::default()).unwrap();
        // 1920 min: Mon 480, Tue 240 (partial), Wed holiday, Thu 480, Fri 360, Sat 240, Mon 11 until 10:00.
        assert_eq!(out["computed"]["items"]["T1"]["finish"], "2027-01-11T10:00");
        assert_eq!(out["computed"]["items"]["T2"]["finish"], "2027-01-12T10:00");
    }
}
