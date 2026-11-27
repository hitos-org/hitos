// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Plan review: the exact checks, without AI, that an expert scheduler would make
//! (network structure, scheduling, resources and tracking). Each finding carries a stable
//! code, a category, the message and a suggestion in the requested language, and the numbers in `data`
//! so that a person or an agent can reason about them. It is a pure function: it reads no clock or disk.
//!
//! Thresholds have defaults; the plan can change them in `project.review` and the caller
//! in `ReviewOptions` (the caller wins, then the plan, then the default).

use crate::calendar::{civil_from_days, format_instant, parse_duration, Calendar, MIN_PER_DAY};
use crate::i18n::{date_short, Lang, Msg};
use crate::model::{outline_order, parse_plan, ConstraintType, Diagnostic, Item, Kind};
use crate::msg;
use crate::resources::ResourceType;
use crate::schedule::{schedule, NodeResult, Options, Schedule};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// A review rule: code, category, severity and catalog keys (title and suggestion).
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    pub code: &'static str,
    pub category: &'static str,
    pub severity: &'static str,
    pub title: &'static str,
    pub hint: &'static str,
}

const fn r(code: &'static str, category: &'static str, severity: &'static str, title: &'static str, hint: &'static str) -> Rule {
    Rule { code, category, severity, title, hint }
}

/// All rules, in documented order. `HIT-Q020`, `HIT-Q021`, `HIT-Q040` and `HIT-C010`
/// are the validation diagnostics of the same name, seen from the review.
pub const RULES: &[Rule] = &[
    r("HIT-Q021", "structure", "warning", "review.t.no_pred", "review.h.no_pred"),
    r("HIT-Q020", "structure", "warning", "review.t.no_succ", "review.h.no_succ"),
    r("HIT-V001", "structure", "info", "review.t.long_duration", "review.h.long_duration"),
    r("HIT-V002", "structure", "warning", "review.t.hard_constraint", "review.h.hard_constraint"),
    r("HIT-V003", "structure", "info", "review.t.long_lag", "review.h.long_lag"),
    r("HIT-V004", "structure", "warning", "review.t.lead", "review.h.lead"),
    r("HIT-V005", "structure", "warning", "review.t.no_deadline", "review.h.no_deadline"),
    r("HIT-V006", "structure", "warning", "review.t.duplicate_name", "review.h.duplicate_name"),
    r("HIT-V007", "structure", "info", "review.t.summary_links", "review.h.summary_links"),
    r("HIT-C010", "schedule", "error", "review.t.negative_slack", "review.h.negative_slack"),
    r("HIT-V010", "schedule", "info", "review.t.near_critical", "review.h.near_critical"),
    r("HIT-V011", "schedule", "error", "review.t.deadline_missed", "review.h.deadline_missed"),
    r("HIT-V012", "schedule", "warning", "review.t.deadline_risk", "review.h.deadline_risk"),
    r("HIT-V013", "schedule", "warning", "review.t.project_slip", "review.h.project_slip"),
    r("HIT-V020", "resources", "warning", "review.t.no_resource", "review.h.no_resource"),
    r("HIT-Q040", "resources", "warning", "review.t.overallocated", "review.h.overallocated"),
    r("HIT-V021", "resources", "warning", "review.t.unavailable", "review.h.unavailable"),
    r("HIT-V030", "tracking", "warning", "review.t.should_start", "review.h.should_start"),
    r("HIT-V031", "tracking", "warning", "review.t.should_finish", "review.h.should_finish"),
    r("HIT-V032", "tracking", "warning", "review.t.behind", "review.h.behind"),
    r("HIT-V033", "tracking", "info", "review.t.ahead", "review.h.ahead"),
    r("HIT-V034", "tracking", "warning", "review.t.finish_slip", "review.h.finish_slip"),
    r("HIT-V035", "tracking", "warning", "review.t.milestone_slip", "review.h.milestone_slip"),
];

pub const CATEGORIES: [&str; 4] = ["structure", "schedule", "resources", "tracking"];
pub const SEVERITIES: [&str; 3] = ["error", "warning", "info"];

pub fn rule(code: &str) -> Option<&'static Rule> {
    RULES.iter().find(|r| r.code == code)
}

/// Name of a category in the language.
pub fn category_name(cat: &str, lang: Lang) -> String {
    let key = match cat {
        "structure" => "review.cat.structure",
        "schedule" => "review.cat.schedule",
        "resources" => "review.cat.resources",
        "tracking" => "review.cat.tracking",
        _ => return cat.to_string(),
    };
    crate::i18n::t(lang, key)
}

/// Name of a severity in the language.
pub fn severity_name(sev: &str, lang: Lang) -> String {
    let key = match sev {
        "error" => "review.sev.error",
        "warning" => "review.sev.warning",
        "info" => "review.sev.info",
        _ => return sev.to_string(),
    };
    crate::i18n::t(lang, key)
}

/// Review options. `None` = whatever `project.review` says or, failing that, the default.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReviewOptions {
    /// Duration, in working days, above which splitting a task is suggested (20).
    pub max_duration_days: Option<f64>,
    /// Lag, in working days, above which it is flagged (10).
    pub max_lag_days: Option<f64>,
    /// Total slack, in working days, below which a task is near-critical (2).
    pub near_critical_days: Option<f64>,
    /// Tolerated project finish slip against the baseline, in working days (0).
    pub project_slip_days: Option<f64>,
    /// Tolerated milestone slip against the baseline, in working days (5).
    pub milestone_slip_days: Option<f64>,
    /// Tolerated difference between expected and reported % complete, in points (25).
    pub progress_tolerance: Option<f64>,
    /// More findings with the same code than this are grouped into one (10); 0 = never group.
    pub group_above: Option<usize>,
    /// Milestone classes that must have a deadline (`["payment"]`).
    pub deadline_classes: Option<Vec<String>>,
    /// Codes not reported (added to those in `project.review`).
    pub ignore: Option<Vec<String>>,
    /// Only these categories (presentation filter; not read from the plan).
    pub only: Option<Vec<String>>,
    /// Minimum severity: `error`, `warning` or `info` (presentation filter; not read from the plan).
    pub min_severity: Option<String>,
}

impl ReviewOptions {
    /// Reads the options from a JSON object (`maxDurationDays`, `maxLagDays`, `nearCriticalDays`,
    /// `projectSlipDays`, `milestoneSlipDays`, `progressTolerance`, `groupAbove`, `deadlineClasses`,
    /// `ignore`, `only`, `min`). A value of the wrong type or an unknown key is an error.
    pub fn from_json(v: &Value) -> Result<ReviewOptions, Msg> {
        let mut o = ReviewOptions::default();
        let Some(m) = v.as_object() else {
            if v.is_null() {
                return Ok(o);
            }
            return Err(msg!("review.bad_options"));
        };
        for (k, x) in m {
            o.set(k, x).map_err(|_| msg!("review.bad_option", name = k))?;
        }
        Ok(o)
    }

    /// Like `from_json`, but skips what it does not understand (for `project.review`, which must not prevent reviewing).
    pub(crate) fn from_plan(v: &Value) -> ReviewOptions {
        let mut o = ReviewOptions::default();
        for (k, x) in v.as_object().into_iter().flatten() {
            if !matches!(k.as_str(), "only" | "min") {
                let _ = o.set(k, x);
            }
        }
        o
    }

    fn set(&mut self, k: &str, x: &Value) -> Result<(), ()> {
        let num = |x: &Value| x.as_f64().filter(|f| f.is_finite() && *f >= 0.0).ok_or(());
        let list = |x: &Value| -> Result<Vec<String>, ()> {
            x.as_array().ok_or(())?.iter().map(|s| s.as_str().map(String::from).ok_or(())).collect()
        };
        match k {
            "maxDurationDays" => self.max_duration_days = Some(num(x)?),
            "maxLagDays" => self.max_lag_days = Some(num(x)?),
            "nearCriticalDays" => self.near_critical_days = Some(num(x)?),
            "projectSlipDays" => self.project_slip_days = Some(num(x)?),
            "milestoneSlipDays" => self.milestone_slip_days = Some(num(x)?),
            "progressTolerance" => self.progress_tolerance = Some(num(x)?),
            "groupAbove" => self.group_above = Some(x.as_u64().ok_or(())? as usize),
            "deadlineClasses" => self.deadline_classes = Some(list(x)?),
            "ignore" => self.ignore = Some(list(x)?),
            "only" => {
                let l = list(x)?;
                if l.iter().any(|c| !CATEGORIES.contains(&c.as_str())) {
                    return Err(());
                }
                self.only = Some(l)
            }
            "min" => {
                let s = x.as_str().ok_or(())?;
                if !SEVERITIES.contains(&s) {
                    return Err(());
                }
                self.min_severity = Some(s.to_string())
            }
            _ => return Err(()),
        }
        Ok(())
    }
}

/// Effective thresholds.
struct Eff {
    max_dur: f64,
    max_lag: f64,
    near: f64,
    project_slip: f64,
    milestone_slip: f64,
    tolerance: f64,
    group_above: usize,
    classes: Vec<String>,
    ignore: BTreeSet<String>,
    only: Option<Vec<String>>,
    min: usize,
}

impl Eff {
    fn new(caller: &ReviewOptions, plan: &ReviewOptions) -> Eff {
        let f = |a: Option<f64>, b: Option<f64>, d: f64| a.or(b).unwrap_or(d);
        let mut ignore: BTreeSet<String> = plan.ignore.clone().unwrap_or_default().into_iter().collect();
        ignore.extend(caller.ignore.clone().unwrap_or_default());
        Eff {
            max_dur: f(caller.max_duration_days, plan.max_duration_days, 20.0),
            max_lag: f(caller.max_lag_days, plan.max_lag_days, 10.0),
            near: f(caller.near_critical_days, plan.near_critical_days, 2.0),
            project_slip: f(caller.project_slip_days, plan.project_slip_days, 0.0),
            milestone_slip: f(caller.milestone_slip_days, plan.milestone_slip_days, 5.0),
            tolerance: f(caller.progress_tolerance, plan.progress_tolerance, 25.0),
            group_above: caller.group_above.or(plan.group_above).unwrap_or(10),
            classes: caller.deadline_classes.clone().or_else(|| plan.deadline_classes.clone()).unwrap_or_else(|| vec!["payment".into()]),
            ignore,
            only: caller.only.clone(),
            min: caller.min_severity.as_deref().and_then(|s| SEVERITIES.iter().position(|x| *x == s)).unwrap_or(2),
        }
    }

    fn to_json(&self) -> Value {
        json!({
            "maxDurationDays": self.max_dur,
            "maxLagDays": self.max_lag,
            "nearCriticalDays": self.near,
            "projectSlipDays": self.project_slip,
            "milestoneSlipDays": self.milestone_slip,
            "progressTolerance": self.tolerance,
            "groupAbove": self.group_above,
            "deadlineClasses": self.classes,
            "ignore": self.ignore,
            "only": self.only.clone().unwrap_or_else(|| CATEGORIES.iter().map(|c| c.to_string()).collect()),
            "min": SEVERITIES[self.min],
        })
    }
}

/// A finding before grouping and translating.
struct Finding {
    code: &'static str,
    item: Option<String>,
    items: Vec<String>,
    msg: Msg,
    data: Value,
}

/// Reviews a document. If the plan cannot be scheduled, returns its error diagnostics.
pub fn review(doc: &Value, opts: &ReviewOptions, lang: Lang) -> Result<Value, Vec<Diagnostic>> {
    let (plan, d) = parse_plan(&crate::reference::calculable(doc));
    let Some(plan) = plan else {
        return Err(d.into_iter().filter(Diagnostic::is_error).collect());
    };
    let s = schedule(plan, Options::default())?;
    let mut r = review_schedule(doc, &s, opts, lang);
    // Items from other plans are reviewed by their owner.
    if let Some(f) = r["findings"].as_array_mut() {
        f.retain(|x| !x["item"].as_str().is_some_and(|i| crate::reference::is_external(doc, i)));
    }
    Ok(r)
}

/// Reviews an already scheduled plan (`s` must come from `doc`).
pub fn review_schedule(doc: &Value, s: &Schedule, opts: &ReviewOptions, lang: Lang) -> Value {
    let plan_opts = ReviewOptions::from_plan(&doc["project"]["review"]);
    let eff = Eff::new(opts, &plan_opts);
    let cx = Ctx::new(doc, s, lang);
    let mut out = Vec::new();
    cx.structure(&eff, &mut out);
    cx.schedule(&eff, &mut out);
    cx.resources(&mut out);
    cx.tracking(&eff, &mut out);
    out.retain(|f| !eff.ignore.contains(f.code));
    let findings = cx.finish(out, &eff);
    let mut summary = json!({"errors": 0, "warnings": 0, "infos": 0, "total": findings.len()});
    let mut by_cat: Map<String, Value> = CATEGORIES.iter().map(|c| (c.to_string(), json!(0))).collect();
    for f in &findings {
        let k = match f["severity"].as_str() {
            Some("error") => "errors",
            Some("warning") => "warnings",
            _ => "infos",
        };
        summary[k] = json!(summary[k].as_u64().unwrap_or(0) + 1);
        let c = f["category"].as_str().unwrap_or("").to_string();
        let n = by_cat.get(&c).and_then(Value::as_u64).unwrap_or(0);
        by_cat.insert(c, json!(n + 1));
    }
    summary["byCategory"] = Value::Object(by_cat);
    json!({"findings": findings, "summary": summary, "options": eff.to_json()})
}

struct Ctx<'a> {
    s: &'a Schedule,
    lang: Lang,
    doc: &'a Value,
    idx: BTreeMap<&'a str, &'a Item>,
    raw: BTreeMap<&'a str, &'a Value>,
    row: BTreeMap<&'a str, usize>,
}

fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

impl<'a> Ctx<'a> {
    fn new(doc: &'a Value, s: &'a Schedule, lang: Lang) -> Ctx<'a> {
        let raw = doc["items"].as_array().into_iter().flatten().filter_map(|i| Some((i["id"].as_str()?, i))).collect();
        let row = outline_order(doc).into_iter().enumerate().map(|(n, id)| (id, n + 1)).collect();
        Ctx { s, lang, doc, idx: s.plan.items.iter().map(|i| (i.id.as_str(), i)).collect(), raw, row }
    }

    fn label(&self, id: &str) -> String {
        self.raw.get(id).and_then(|v| v["name"].as_str()).filter(|n| !n.trim().is_empty()).unwrap_or(id).to_string()
    }

    fn cal(&self, id: &str) -> &'a Calendar {
        let c = self.idx.get(id).map_or(&self.s.plan.calendar, |i| &i.calendar);
        &self.s.plan.calendars[c]
    }

    fn mpd(&self, id: &str) -> i64 {
        self.cal(id).minutes_per_day.max(1)
    }

    /// Working minutes → working days of the item's calendar, with two decimals.
    fn days(&self, id: &str, minutes: i64) -> f64 {
        round2(minutes as f64 / self.mpd(id) as f64)
    }

    /// Number for a message: integer if it is one, otherwise with one decimal and the language's decimal comma.
    fn num(&self, x: f64) -> String {
        let r = (x * 10.0).round() / 10.0;
        let s = if r.fract() == 0.0 { format!("{}", r as i64) } else { format!("{r:.1}") };
        match self.lang {
            Lang::Es | Lang::De => s.replace('.', ","),
            _ => s,
        }
    }

    /// Working days with their unit, singular or plural: «1 día laborable», «2,5 días laborables».
    fn wd(&self, x: f64) -> String {
        let n = self.num(x);
        let key = if n == "1" { "review.u.day" } else { "review.u.days" };
        crate::i18n::fill(&crate::i18n::t(self.lang, key), &|k| (k == "n").then(|| n.clone()))
    }

    /// Short date of an instant. A finish at midnight is the previous day.
    fn date(&self, t: i64, finish: bool) -> String {
        let t = if finish && t.rem_euclid(MIN_PER_DAY) == 0 { t - 1 } else { t };
        let (y, m, d) = civil_from_days(t.div_euclid(MIN_PER_DAY));
        date_short(self.lang, y, m, d)
    }

    fn node(&self, id: &str) -> Option<&'a NodeResult> {
        self.s.nodes.get(id)
    }

    /// Finished: with actual finish, or with actual start and 100 %.
    fn done(it: &Item) -> bool {
        it.actual_finish.is_some() || (it.actual_start.is_some() && it.percent >= 100)
    }

    /// Work items (tasks and milestones) in row order.
    fn work_items(&self) -> Vec<&'a Item> {
        let mut v: Vec<&Item> = self.s.plan.items.iter().filter(|i| i.kind != Kind::Summary).collect();
        v.sort_by_key(|i| self.row.get(i.id.as_str()).copied().unwrap_or(usize::MAX));
        v
    }

    fn one(&self, code: &'static str, id: &str, msg: Msg, data: Value) -> Finding {
        Finding { code, item: Some(id.to_string()), items: vec![], msg, data }
    }

    fn structure(&self, eff: &Eff, out: &mut Vec<Finding>) {
        let plan = &self.s.plan;
        let with_pred: BTreeSet<&str> = plan.links.iter().map(|l| l.to.as_str()).collect();
        let with_succ: BTreeSet<&str> = plan.links.iter().map(|l| l.from.as_str()).collect();
        let work = self.work_items();
        let first = work.first().map(|i| i.id.as_str());
        for it in &work {
            let id = it.id.as_str();
            let Some(n) = self.node(id) else { continue };
            if it.kind != Kind::Task || Self::done(it) {
                continue;
            }
            let task = self.label(id);
            // The first activity starts with the project; the others should depend on something.
            if !with_pred.contains(id) && it.constraint_at.is_none() && Some(id) != first && work.len() > 1 {
                out.push(self.one("HIT-Q021", id, msg!("review.m.no_pred", task = &task), json!({})));
            }
            // The last activity closes the project; the others should feed into something.
            if !with_succ.contains(id) && n.ef != self.s.finish {
                out.push(self.one("HIT-Q020", id, msg!("review.m.no_succ", task = &task), json!({"finish": format_instant(n.ef)})));
            }
            let limit = (eff.max_dur * self.mpd(id) as f64).round() as i64;
            if it.duration > limit {
                let days = self.days(id, it.duration);
                out.push(self.one(
                    "HIT-V001",
                    id,
                    msg!("review.m.long_duration", task = &task, days = self.wd(days), limit = self.wd(eff.max_dur)),
                    json!({"durationDays": days, "limitDays": eff.max_dur}),
                ));
            }
            if let (ConstraintType::Mso | ConstraintType::Mfo | ConstraintType::Snlt | ConstraintType::Fnlt, Some(t)) = (it.constraint, it.constraint_at) {
                let finish = matches!(it.constraint, ConstraintType::Mfo | ConstraintType::Fnlt);
                let slack = self.days(id, n.total);
                out.push(self.one(
                    "HIT-V002",
                    id,
                    msg!("review.m.hard_constraint", task = &task, constraint = crate::edit::constraint_name(it.constraint.as_str(), self.lang),
                        date = self.date(t, finish), slack = self.wd(slack)),
                    json!({"constraint": it.constraint.as_str(), "date": format_instant(t), "totalSlackDays": slack}),
                ));
            }
        }
        // Lags and links with summary tasks: on the written links, not on the expanded ones.
        let mut summary_links: BTreeMap<&str, usize> = BTreeMap::new();
        for l in self.doc["links"].as_array().into_iter().flatten() {
            let (Some(from), Some(to)) = (l["from"].as_str(), l["to"].as_str()) else { continue };
            let (Some(fi), Some(ti)) = (self.idx.get(from), self.idx.get(to)) else { continue };
            for x in [fi, ti] {
                if x.kind == Kind::Summary {
                    *summary_links.entry(x.id.as_str()).or_default() += 1;
                }
            }
            if l["strength"].as_str() == Some("info") || Self::done(ti) {
                continue;
            }
            let Some(lag) = l["lag"].as_str() else { continue };
            let lc = l["lagCalendar"].as_str().and_then(|c| plan.calendars.get(c)).unwrap_or_else(|| self.cal(to));
            let mpd = lc.minutes_per_day.max(1);
            let minutes = match lag.strip_suffix('%') {
                Some(p) => match (p.trim().parse::<i64>(), fi.kind) {
                    (Ok(p), Kind::Task) => fi.duration * p / 100,
                    _ => continue,
                },
                None => match parse_duration(lag, mpd) {
                    Some(m) => m,
                    None => continue,
                },
            };
            let days = round2(minutes as f64 / mpd as f64);
            let kind = l["type"].as_str().unwrap_or("FS");
            let data = json!({"from": from, "to": to, "type": kind, "lag": lag, "lagDays": days, "limitDays": eff.max_lag});
            let (fl, tl) = (self.label(from), self.label(to));
            if minutes < 0 {
                out.push(self.one("HIT-V004", to, msg!("review.m.lead", from = &fl, to = &tl, kind = kind, days = self.wd(-days)), data));
            } else if minutes as f64 > eff.max_lag * mpd as f64 {
                out.push(self.one(
                    "HIT-V003",
                    to,
                    msg!("review.m.long_lag", from = &fl, to = &tl, kind = kind, days = self.wd(days), limit = self.wd(eff.max_lag)),
                    data,
                ));
            }
        }
        for it in &work {
            let class = self.raw.get(it.id.as_str()).and_then(|v| v["class"].as_str());
            if let Some(c) = class.filter(|c| it.kind == Kind::Milestone && it.deadline.is_none() && !Self::done(it) && eff.classes.iter().any(|x| x == c)) {
                out.push(self.one("HIT-V005", &it.id, msg!("review.m.no_deadline", task = self.label(&it.id), class = c), json!({"class": c})));
            }
        }
        // Repeated names under the same summary task (ignoring case and leading/trailing spaces).
        let mut names: BTreeMap<(String, String), Vec<&str>> = BTreeMap::new();
        for it in &plan.items {
            let Some(nm) = self.raw.get(it.id.as_str()).and_then(|v| v["name"].as_str()).map(str::trim).filter(|n| !n.is_empty()) else { continue };
            names.entry((it.parent.clone().unwrap_or_default(), nm.to_lowercase())).or_default().push(&it.id);
        }
        for ids in names.values().filter(|v| v.len() > 1) {
            let mut ids = ids.clone();
            ids.sort_by_key(|i| self.row.get(i).copied().unwrap_or(usize::MAX));
            let name = self.label(ids[0]);
            out.push(Finding {
                code: "HIT-V006",
                item: Some(ids[0].to_string()),
                items: ids.iter().map(|s| s.to_string()).collect(),
                msg: msg!("review.m.duplicate_name", name = &name, count = ids.len()),
                data: json!({"name": name, "count": ids.len()}),
            });
        }
        for (id, n) in summary_links {
            out.push(self.one("HIT-V007", id, msg!("review.m.summary_links", task = self.label(id), count = n), json!({"links": n})));
        }
    }

    fn schedule(&self, eff: &Eff, out: &mut Vec<Finding>) {
        let mut missed = BTreeSet::new();
        for it in self.work_items() {
            let id = it.id.as_str();
            let Some(n) = self.node(id) else { continue };
            if Self::done(it) {
                continue;
            }
            let task = self.label(id);
            let cal = self.cal(id);
            let near = (eff.near * self.mpd(id) as f64).round() as i64;
            if let Some(dl) = it.deadline {
                let common = json!({"deadline": format_instant(dl), "finish": format_instant(n.ef)});
                if n.ef > dl {
                    let late = self.days(id, cal.work_between(dl, n.ef));
                    let mut data = common;
                    data["lateDays"] = json!(late);
                    out.push(self.one(
                        "HIT-V011",
                        id,
                        msg!("review.m.deadline_missed", task = &task, finish = self.date(n.ef, true), deadline = self.date(dl, true), days = self.wd(late)),
                        data,
                    ));
                    missed.insert(id);
                } else {
                    let margin = cal.work_between(n.ef, dl);
                    if margin < near {
                        let m = self.days(id, margin);
                        let mut data = common;
                        data["marginDays"] = json!(m);
                        data["limitDays"] = json!(eff.near);
                        out.push(self.one(
                            "HIT-V012",
                            id,
                            msg!("review.m.deadline_risk", task = &task, finish = self.date(n.ef, true), deadline = self.date(dl, true), days = self.wd(m)),
                            data,
                        ));
                    }
                }
            }
            let slack = self.days(id, n.total);
            if n.total < 0 && !missed.contains(id) {
                out.push(self.one("HIT-C010", id, msg!("review.m.negative_slack", task = &task, days = self.wd(-slack)), json!({"totalSlackDays": slack})));
            } else if n.total > 0 && n.total < near {
                out.push(self.one(
                    "HIT-V010",
                    id,
                    msg!("review.m.near_critical", task = &task, days = self.wd(slack), limit = self.wd(eff.near)),
                    json!({"totalSlackDays": slack, "limitDays": eff.near}),
                ));
            }
        }
        if let Some(bf) = self.s.plan.baseline.as_ref().and_then(|b| b.items.values().map(|x| x.1).max()) {
            let cal = &self.s.plan.calendars[&self.s.plan.calendar];
            let var = round2(cal.work_between(bf, self.s.finish) as f64 / cal.minutes_per_day.max(1) as f64);
            if var > eff.project_slip {
                out.push(Finding {
                    code: "HIT-V013",
                    item: None,
                    items: vec![],
                    msg: msg!("review.m.project_slip", finish = self.date(self.s.finish, true), baseline = self.date(bf, true), days = self.wd(var)),
                    data: json!({"finish": format_instant(self.s.finish), "baselineFinish": format_instant(bf), "varianceDays": var, "limitDays": eff.project_slip}),
                });
            }
        }
    }

    fn resources(&self, out: &mut Vec<Finding>) {
        let plan = &self.s.plan;
        if !plan.resources.iter().any(|r| r.rtype == ResourceType::Work) {
            return;
        }
        let work_res = |rid: &str| plan.resources.iter().any(|r| r.id == rid && r.rtype == ResourceType::Work);
        for it in self.work_items() {
            if it.kind == Kind::Task && it.duration > 0 && !Self::done(it) && !plan.assignments.iter().any(|a| a.task == it.id && work_res(&a.resource)) {
                out.push(self.one("HIT-V020", &it.id, msg!("review.m.no_resource", task = self.label(&it.id)), json!({})));
            }
        }
        for (rid, load) in &self.s.loads {
            let Some(&first) = load.over_days.first() else { continue };
            let r = plan.resources.iter().find(|r| &r.id == rid).unwrap();
            let over: BTreeSet<i64> = load.over_days.iter().copied().collect();
            let mut items: Vec<String> = plan
                .assignments
                .iter()
                .filter(|a| &a.resource == rid)
                .filter(|a| {
                    self.node(&a.task).is_some_and(|n| over.range(n.es.div_euclid(MIN_PER_DAY)..=(n.ef - 1).div_euclid(MIN_PER_DAY)).next().is_some())
                })
                .map(|a| a.task.clone())
                .collect();
            items.sort_by_key(|i| self.row.get(i.as_str()).copied().unwrap_or(usize::MAX));
            out.push(Finding {
                code: "HIT-Q040",
                item: None,
                items,
                msg: msg!("review.m.overallocated", resource = &r.name, days = over.len(), first = self.date(first * MIN_PER_DAY, false), peak = load.peak),
                data: json!({"resource": rid, "days": over.len(), "first": crate::resources::day_text(first), "peakPercent": load.peak}),
            });
        }
        for a in &plan.assignments {
            let Some(r) = plan.resources.iter().find(|r| r.id == a.resource && r.rtype == ResourceType::Work) else { continue };
            let (Some(n), Some(it)) = (self.node(&a.task), self.idx.get(a.task.as_str())) else { continue };
            if r.availability.is_empty() || Self::done(it) || n.ef <= n.es {
                continue;
            }
            let cal = self.cal(&a.task);
            let zero: Vec<i64> = (n.es.div_euclid(MIN_PER_DAY)..=(n.ef - 1).div_euclid(MIN_PER_DAY))
                .filter(|d| r.units_on(*d) == 0 && cal.work_between(n.es.max(d * MIN_PER_DAY), n.ef.min((d + 1) * MIN_PER_DAY)) > 0)
                .collect();
            if let Some(&first) = zero.first() {
                out.push(self.one(
                    "HIT-V021",
                    &a.task,
                    msg!("review.m.unavailable", resource = &r.name, task = self.label(&a.task), days = zero.len(), first = self.date(first * MIN_PER_DAY, false)),
                    json!({"resource": r.id, "zeroDays": zero.len(), "first": crate::resources::day_text(first)}),
                ));
            }
        }
    }

    fn tracking(&self, eff: &Eff, out: &mut Vec<Finding>) {
        let plan = &self.s.plan;
        let bl = plan.baseline.as_ref();
        let work = self.work_items();
        let mut overdue = BTreeSet::new();
        if let Some(status) = plan.status_date {
            // Expected dates: the baseline's; without one, those of the plan scheduled without a status date
            // (where each task would be if nothing had slipped for lack of progress reporting).
            let needs_free = work.iter().any(|i| !Self::done(i) && bl.map_or(true, |b| !b.items.contains_key(&i.id)));
            let free = needs_free
                .then(|| {
                    let mut p = plan.clone();
                    p.status_date = None;
                    schedule(p, Options::default()).ok()
                })
                .flatten();
            for it in &work {
                let id = it.id.as_str();
                if Self::done(it) {
                    continue;
                }
                let (ps, pf, basis) = match bl.and_then(|b| b.items.get(id)) {
                    Some(&(s, f)) => (s, f, "baseline"),
                    None => match free.as_ref().and_then(|f| f.nodes.get(id)) {
                        Some(n) => (n.es, n.ef, "schedule"),
                        None => continue,
                    },
                };
                let cal = self.cal(id);
                let task = self.label(id);
                let started = it.actual_start.is_some();
                if pf <= status {
                    let late = self.days(id, cal.work_between(pf, status));
                    out.push(self.one(
                        "HIT-V031",
                        id,
                        msg!("review.m.should_finish", task = &task, finish = self.date(pf, true), days = self.wd(late)),
                        json!({"plannedFinish": format_instant(pf), "statusDate": format_instant(status), "lateDays": late,
                            "percentComplete": it.percent, "started": started, "basis": basis}),
                    ));
                    overdue.insert(id);
                } else if it.kind == Kind::Task && it.duration > 0 && !started && ps < status {
                    let late = self.days(id, cal.work_between(ps, status));
                    if late > 0.0 {
                        out.push(self.one(
                            "HIT-V030",
                            id,
                            msg!("review.m.should_start", task = &task, start = self.date(ps, false), days = self.wd(late)),
                            json!({"plannedStart": format_instant(ps), "statusDate": format_instant(status), "lateDays": late, "basis": basis}),
                        ));
                    }
                } else if it.kind == Kind::Task && started {
                    let total = cal.work_between(ps, pf);
                    if total > 0 {
                        let elapsed = cal.work_between(ps, status.min(pf)).max(0);
                        let expected = (elapsed as f64 * 100.0 / total as f64).round();
                        let diff = expected - it.percent as f64;
                        let data = json!({"expectedPercent": expected, "percentComplete": it.percent, "differencePoints": diff,
                            "tolerancePoints": eff.tolerance, "plannedStart": format_instant(ps), "plannedFinish": format_instant(pf), "basis": basis});
                        let (e, a) = (self.num(expected), it.percent.to_string());
                        if diff > eff.tolerance {
                            out.push(self.one("HIT-V032", id, msg!("review.m.behind", task = &task, expected = e, actual = a), data));
                        } else if -diff > eff.tolerance {
                            out.push(self.one("HIT-V033", id, msg!("review.m.ahead", task = &task, expected = e, actual = a), data));
                        }
                    }
                }
            }
        }
        let Some(bl) = bl else { return };
        for it in &work {
            let id = it.id.as_str();
            let (Some(n), Some(&(_, bf))) = (self.node(id), bl.items.get(id)) else { continue };
            if Self::done(it) || overdue.contains(id) {
                continue;
            }
            let var = self.days(id, self.cal(id).work_between(bf, n.ef));
            let data = json!({"finish": format_instant(n.ef), "baselineFinish": format_instant(bf), "varianceDays": var});
            let task = self.label(id);
            if it.kind == Kind::Task && it.actual_start.is_some() && var > 0.0 {
                out.push(self.one(
                    "HIT-V034",
                    id,
                    msg!("review.m.finish_slip", task = &task, finish = self.date(n.ef, true), baseline = self.date(bf, true), days = self.wd(var)),
                    data,
                ));
            } else if it.kind == Kind::Milestone && var > eff.milestone_slip {
                let mut data = data;
                data["limitDays"] = json!(eff.milestone_slip);
                out.push(self.one(
                    "HIT-V035",
                    id,
                    msg!("review.m.milestone_slip", task = &task, finish = self.date(n.ef, true), baseline = self.date(bf, true), days = self.wd(var)),
                    data,
                ));
            }
        }
    }

    /// Groups, filters, sorts and translates.
    fn finish(&self, list: Vec<Finding>, eff: &Eff) -> Vec<Value> {
        let lang = self.lang;
        let first_row = |f: &Finding| f.item.iter().chain(f.items.iter()).filter_map(|i| self.row.get(i.as_str()).copied()).min().unwrap_or(0);
        let mut by_code: BTreeMap<&'static str, Vec<Finding>> = BTreeMap::new();
        for f in list {
            by_code.entry(f.code).or_default().push(f);
        }
        let mut rows: Vec<(usize, usize, &'static str, String, Value)> = Vec::new();
        for (code, mut fs) in by_code {
            let rule = rule(code).expect("regla conocida");
            let sev = SEVERITIES.iter().position(|s| *s == rule.severity).unwrap();
            if sev > eff.min || eff.only.as_ref().is_some_and(|o| !o.iter().any(|c| c == rule.category)) {
                continue;
            }
            fs.sort_by_key(|f| (first_row(f), f.item.clone()));
            let per_item = fs.iter().all(|f| f.item.is_some() && f.items.is_empty());
            let base = |item: Value, items: Option<Vec<String>>, message: String, data: Value| {
                let mut v = json!({
                    "code": code, "severity": rule.severity, "category": rule.category, "item": item,
                    "title": crate::i18n::t(lang, rule.title), "message": message,
                    "hint": crate::i18n::t(lang, rule.hint), "data": data,
                });
                if let Some(i) = items {
                    v["items"] = json!(i);
                }
                v
            };
            if per_item && eff.group_above > 0 && fs.len() > eff.group_above {
                let ids: Vec<String> = fs.iter().filter_map(|f| f.item.clone()).collect();
                let mut sample: Vec<String> = ids.iter().take(5).map(|i| self.label(i)).collect();
                if ids.len() > 5 {
                    sample.push("…".into());
                }
                let message = msg!("review.m.group", title = Msg::new(rule.title), count = ids.len(), list = sample.join(", ")).render(lang);
                let details: Vec<Value> = fs
                    .iter()
                    .map(|f| {
                        let mut d = f.data.clone();
                        if let Value::Object(m) = &mut d {
                            m.insert("item".into(), json!(f.item));
                        }
                        d
                    })
                    .collect();
                let row = first_row(&fs[0]);
                let v = base(Value::Null, Some(ids), message, json!({"count": fs.len(), "details": details}));
                rows.push((sev, row, code, String::new(), v));
                continue;
            }
            for f in &fs {
                let items = (!f.items.is_empty()).then(|| f.items.clone());
                let v = base(json!(f.item), items, f.msg.render(lang), f.data.clone());
                rows.push((sev, first_row(f), code, f.item.clone().unwrap_or_default(), v));
            }
        }
        rows.sort_by(|a, b| (a.0, a.1, a.2, &a.3).cmp(&(b.0, b.1, b.2, &b.3)));
        rows.into_iter().map(|r| r.4).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(extra: Value) -> Value {
        let mut d = json!({"hitos":"0.1","project":{"start":"2027-01-04"},
            "items":[{"id":"A","type":"task","name":"Alpha","duration":"P5D"},{"id":"B","type":"task","name":"Beta","duration":"P5D"},
                     {"id":"M","type":"milestone","name":"End"}],
            "links":[{"from":"A","to":"B"},{"from":"B","to":"M"}]});
        if let (Value::Object(a), Value::Object(b)) = (&mut d, extra) {
            for (k, v) in b {
                a.insert(k, v);
            }
        }
        d
    }

    fn codes(v: &Value) -> Vec<String> {
        v["findings"].as_array().unwrap().iter().map(|f| f["code"].as_str().unwrap().to_string()).collect()
    }

    #[test]
    fn plan_limpio_sin_hallazgos() {
        let v = review(&plan(json!({})), &ReviewOptions::default(), Lang::En).unwrap();
        assert_eq!(codes(&v), Vec::<String>::new(), "{v}");
        assert_eq!(v["summary"]["total"], 0);
        assert_eq!(v["options"]["maxDurationDays"], 20.0);
    }

    #[test]
    fn estructura_y_orden() {
        let d = json!({"hitos":"0.1","project":{"start":"2027-01-04"},
            "items":[{"id":"A","type":"task","name":"Alpha","duration":"P30D"},{"id":"B","type":"task","name":"Beta","duration":"P2D"},
                     {"id":"C","type":"task","name":"Beta","duration":"P1D"},{"id":"P","type":"milestone","name":"Pay","class":"payment"}],
            "links":[{"from":"A","to":"P","lag":"-P2D"},{"from":"B","to":"C","lag":"P12D"}]});
        let v = review(&d, &ReviewOptions::default(), Lang::Es).unwrap();
        // A: long; B: no predecessor (not the first); C: no successor; P: no deadline; lead A→P; lag B→C; repeated names.
        let c = codes(&v);
        assert_eq!(c, ["HIT-Q021", "HIT-V006", "HIT-Q020", "HIT-V004", "HIT-V005", "HIT-V001", "HIT-V003"], "{v:#}");
        let lead = &v["findings"][3];
        assert_eq!(lead["item"], "P");
        assert_eq!(lead["data"]["lagDays"], -2.0);
        assert!(lead["message"].as_str().unwrap().contains("«Alpha»"));
        assert_eq!(v["summary"]["warnings"], 5);
        assert_eq!(v["summary"]["infos"], 2);
        assert_eq!(v["summary"]["byCategory"]["structure"], 7);
    }

    #[test]
    fn opciones_del_plan_y_de_quien_llama() {
        let mut d = plan(json!({}));
        d["items"][0]["duration"] = json!("P12D");
        d["project"]["review"] = json!({"maxDurationDays": 10, "maxLagDays": "x"});
        let v = review(&d, &ReviewOptions::default(), Lang::En).unwrap();
        assert_eq!(codes(&v), ["HIT-V001"]);
        assert_eq!(v["options"]["maxLagDays"], 10.0);
        let o = ReviewOptions::from_json(&json!({"maxDurationDays": 15})).unwrap();
        assert!(codes(&review(&d, &o, Lang::En).unwrap()).is_empty());
        let o = ReviewOptions::from_json(&json!({"ignore": ["HIT-V001"]})).unwrap();
        assert!(codes(&review(&d, &o, Lang::En).unwrap()).is_empty());
        let o = ReviewOptions::from_json(&json!({"min": "warning"})).unwrap();
        assert!(codes(&review(&d, &o, Lang::En).unwrap()).is_empty());
        assert!(ReviewOptions::from_json(&json!({"nope": 1})).is_err());
        assert!(ReviewOptions::from_json(&json!({"only": ["x"]})).is_err());
    }

    #[test]
    fn agrupa_cuando_hay_muchos() {
        let items: Vec<Value> = (0..5).map(|i| json!({"id": format!("T{i}"), "type": "task", "duration": "P30D"})).collect();
        let d = json!({"hitos":"0.1","project":{"start":"2027-01-04","review":{"groupAbove":3}},"items":items,
            "links":[{"from":"T0","to":"T1"},{"from":"T1","to":"T2"},{"from":"T2","to":"T3"},{"from":"T3","to":"T4"}]});
        let v = review(&d, &ReviewOptions::default(), Lang::En).unwrap();
        let f = &v["findings"][0];
        assert_eq!(f["code"], "HIT-V001");
        assert!(f["item"].is_null());
        assert_eq!(f["items"], json!(["T0", "T1", "T2", "T3", "T4"]));
        assert_eq!(f["data"]["count"], 5);
        assert_eq!(f["data"]["details"][4]["item"], "T4");
        assert_eq!(f["data"]["details"][4]["durationDays"], 30.0);
    }

    #[test]
    fn fecha_limite_y_holgura() {
        let mut d = plan(json!({}));
        d["items"][2]["deadline"] = json!("2027-01-14");
        // M finishes on 15/01 at 17:00: 1 day after its deadline; A and B have negative slack.
        let v = review(&d, &ReviewOptions::default(), Lang::En).unwrap();
        assert_eq!(codes(&v), ["HIT-C010", "HIT-C010", "HIT-V011"], "{v:#}");
        assert_eq!(v["findings"][2]["data"]["lateDays"], 1.0);
        d["items"][2]["deadline"] = json!("2027-01-15");
        let v = review(&d, &ReviewOptions::default(), Lang::En).unwrap();
        assert_eq!(codes(&v), ["HIT-V012"]);
        assert_eq!(v["findings"][0]["data"]["marginDays"], 0.0);
    }

    #[test]
    fn seguimiento() {
        // Status date Monday 11/01: A (01/04–01/08) should have finished; B, started on the 11th, is on schedule.
        let mut d = plan(json!({}));
        d["project"]["statusDate"] = json!("2027-01-13");
        d["items"][1]["actualStart"] = json!("2027-01-11");
        d["items"][1]["percentComplete"] = json!(0);
        d["items"][0]["actualStart"] = json!("2027-01-04");
        d["items"][0]["percentComplete"] = json!(40);
        let v = review(&d, &ReviewOptions::default(), Lang::En).unwrap();
        let c = codes(&v);
        assert!(c.contains(&"HIT-V031".to_string()), "{v:#}");
        let f = v["findings"].as_array().unwrap().iter().find(|f| f["code"] == "HIT-V031").unwrap();
        assert_eq!(f["item"], "A");
        assert_eq!(f["data"]["basis"], "schedule");
        // B: 2 of 5 days elapsed = 40 % expected, 0 % reported → behind.
        let b = v["findings"].as_array().unwrap().iter().find(|f| f["code"] == "HIT-V032").unwrap();
        assert_eq!(b["item"], "B");
        assert_eq!(b["data"]["expectedPercent"], 40.0);
    }

    #[test]
    fn tres_idiomas() {
        let mut d = plan(json!({}));
        d["items"][0]["duration"] = json!("P25D");
        for (l, s) in [(Lang::En, "“Alpha” lasts 25 working days"), (Lang::Es, "«Alpha» dura 25 días laborables"), (Lang::De, "„Alpha“ dauert 25 Arbeitstage")] {
            let v = review(&d, &ReviewOptions::default(), l).unwrap();
            assert!(v["findings"][0]["message"].as_str().unwrap().starts_with(s), "{}", v["findings"][0]["message"]);
        }
    }

    #[test]
    fn plan_con_errores() {
        let d = json!({"hitos":"0.1","project":{},"items":[]});
        assert!(review(&d, &ReviewOptions::default(), Lang::En).unwrap_err().iter().any(|x| x.code == "HIT-E003"));
    }
}
