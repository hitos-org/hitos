// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Weekly overview (§7.14): what each person has this week and the next ones, with a status per task
//! (done, blocked, late, in progress, waiting, not started). It is what the Week view draws and what the
//! weekly e-mail draft says: neither computes anything. Late uses the plan review's planned dates (§6.2).

use crate::calendar::{civil_from_days, format_instant, weekday, MIN_PER_DAY};
use crate::i18n::{date_short, t, weekday_short, Lang, Msg};
use crate::model::{outline_order, Item, Kind, LinkType};
use crate::resources::ResourceType;
use crate::schedule::{schedule, Schedule};
use crate::msg;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Weeks shown when the caller does not say (this one and the next).
pub const DEFAULT_WEEKS: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    Done,
    Blocked,
    Late,
    InProgress,
    Waiting,
    NotStarted,
}

impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Status::Done => "done",
            Status::Blocked => "blocked",
            Status::Late => "late",
            Status::InProgress => "inProgress",
            Status::Waiting => "waiting",
            Status::NotStarted => "notStarted",
        }
    }
}

/// Finished: with actual finish, or with actual start and 100 % (as in the review).
pub(crate) fn done(it: &Item) -> bool {
    it.actual_finish.is_some() || (it.actual_start.is_some() && it.percent >= 100)
}

/// Readable date with weekday: `Fri 28/11/2026`. A finish at midnight belongs to the day before.
pub(crate) fn day_text(lang: Lang, t: i64, finish: bool) -> String {
    let t = if finish && t.rem_euclid(MIN_PER_DAY) == 0 { t - 1 } else { t };
    let day = t.div_euclid(MIN_PER_DAY);
    let (y, m, d) = civil_from_days(day);
    format!("{} {}", weekday_short(lang, weekday(day)), date_short(lang, y, m, d))
}

fn ymd(day: i64) -> String {
    let (y, m, d) = civil_from_days(day);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Weekly overview of a calculated plan. `today` (a day number) is the reference when the plan has no
/// status date; `weeks` how many weeks are shown, starting with the one that contains the reference.
pub fn week(doc: &Value, s: &Schedule, today: Option<i64>, weeks: usize, lang: Lang) -> Result<Value, Msg> {
    let plan = &s.plan;
    let (reference, basis) = match (plan.status_date, today) {
        (Some(sd), _) => (sd, "statusDate"),
        (None, Some(d)) => (d * MIN_PER_DAY, "today"),
        (None, None) => return Err(msg!("week.no_date")),
    };
    let weeks = weeks.clamp(1, 26);
    let first = {
        let day = reference.div_euclid(MIN_PER_DAY);
        day - (weekday(day) - 1)
    };
    let raw: BTreeMap<&str, &Value> = doc["items"].as_array().into_iter().flatten().filter_map(|i| Some((i["id"].as_str()?, i))).collect();
    let idx: BTreeMap<&str, &Item> = plan.items.iter().map(|i| (i.id.as_str(), i)).collect();
    let row: BTreeMap<&str, usize> = outline_order(doc).into_iter().enumerate().map(|(n, id)| (id, n + 1)).collect();
    let name = |id: &str| raw.get(id).and_then(|v| v["name"].as_str()).filter(|n| !n.trim().is_empty()).unwrap_or(id).to_string();
    let res_name: BTreeMap<&str, &str> = plan.resources.iter().map(|r| (r.id.as_str(), if r.name.trim().is_empty() { r.id.as_str() } else { r.name.as_str() })).collect();

    // Leaves under each summary, to know whether a summary predecessor has started or finished.
    let mut leaves: BTreeMap<&str, Vec<&Item>> = BTreeMap::new();
    for it in plan.items.iter().filter(|i| i.kind != Kind::Summary) {
        let mut p = it.parent.as_deref();
        while let Some(x) = p {
            leaves.entry(x).or_default().push(it);
            p = idx.get(x).and_then(|i| i.parent.as_deref());
        }
    }
    let is_done = |id: &str| match idx.get(id) {
        Some(i) if i.kind == Kind::Summary => leaves.get(id).is_some_and(|l| !l.is_empty() && l.iter().all(|x| done(x))),
        Some(i) => done(i),
        None => true,
    };
    let is_started = |id: &str| match idx.get(id) {
        Some(i) if i.kind == Kind::Summary => leaves.get(id).is_some_and(|l| l.iter().any(|x| x.actual_start.is_some())),
        Some(i) => i.actual_start.is_some(),
        None => true,
    };

    // Planned dates, as in the review (§6.2): the baseline's, or those of the plan without status date.
    let free = plan.status_date.and_then(|_| {
        let mut p = plan.clone();
        p.status_date = None;
        schedule(p, s.opt).ok()
    });
    let free = free.as_ref().unwrap_or(s);
    let tolerance = crate::review::ReviewOptions::from_plan(&doc["project"]["review"]).progress_tolerance.unwrap_or(25.0);

    // Who answers for an item: its own `responsible` or the nearest phase's. It is never filled in with the
    // assigned resources: those are who does the work (`assigned`), a different question.
    let own = |id: &str| raw.get(id).and_then(|v| v["responsible"].as_str());
    let responsible = |it: &Item| -> (Option<String>, &'static str) {
        if let Some(r) = own(&it.id) {
            return (Some(r.to_string()), "item");
        }
        let mut p = it.parent.as_deref();
        while let Some(x) = p {
            if let Some(r) = own(x) {
                return (Some(r.to_string()), "phase");
            }
            p = idx.get(x).and_then(|i| i.parent.as_deref());
        }
        (None, "none")
    };
    // Who does it: its assigned work resources, in assignment order.
    let work: BTreeSet<&str> = plan.resources.iter().filter(|r| r.rtype == ResourceType::Work).map(|r| r.id.as_str()).collect();
    let assigned = |id: &str| -> Vec<String> {
        let mut v: Vec<String> = vec![];
        for a in plan.assignments.iter().filter(|a| a.task == id && work.contains(a.resource.as_str())) {
            if !v.contains(&a.resource) {
                v.push(a.resource.clone());
            }
        }
        v
    };

    let mut rows: Vec<(i64, usize, Value)> = vec![];
    for it in plan.items.iter().filter(|i| i.kind != Kind::Summary && !i.external) {
        let id = it.id.as_str();
        let Some(n) = s.nodes.get(id) else { continue };
        let (start, finish) = (n.es, n.ef);
        let fin = done(it);
        // The first shown week it falls in; -1: before them and not finished.
        let wk = if !fin && finish <= first * MIN_PER_DAY {
            -1
        } else {
            match (0..weeks as i64).find(|k| {
                let (a, b) = ((first + 7 * k) * MIN_PER_DAY, (first + 7 * (k + 1)) * MIN_PER_DAY);
                start < b && (finish > a || (start == finish && start >= a))
            }) {
                Some(k) => k,
                None => continue,
            }
        };
        let cal = &plan.calendars[&it.calendar];
        let started = it.actual_start.is_some();

        // Why it is late (§7.14), with the review's rules.
        let mut late: Vec<Value> = vec![];
        let mut notes: Vec<String> = vec![];
        if !fin {
            let planned = match plan.baseline.as_ref().and_then(|b| b.items.get(id)) {
                Some(&(a, b)) => Some((a, b)),
                None => free.nodes.get(id).map(|x| (x.es, x.ef)),
            };
            if let Some((ps, pf)) = planned {
                if pf <= reference {
                    late.push(json!({"reason": "finish", "date": format_instant(pf)}));
                    notes.push(t(lang, "week.n.should_finish").replace("{date}", &day_text(lang, pf, true)));
                } else if it.kind == Kind::Task && it.duration > 0 && !started && ps < reference && cal.work_between(ps, reference) > 0 {
                    late.push(json!({"reason": "start", "date": format_instant(ps)}));
                    notes.push(t(lang, "week.n.should_start").replace("{date}", &day_text(lang, ps, false)));
                } else if it.kind == Kind::Task && started {
                    let total = cal.work_between(ps, pf);
                    if total > 0 {
                        let elapsed = cal.work_between(ps, reference.min(pf)).max(0);
                        let expected = (elapsed as f64 * 100.0 / total as f64).round();
                        if expected - it.percent as f64 > tolerance {
                            late.push(json!({"reason": "behind", "expectedPercent": expected}));
                            notes.push(t(lang, "week.n.behind").replace("{expected}", &format!("{expected}")));
                        }
                    }
                }
            }
            if late.is_empty() {
                if let Some(&(_, bf)) = plan.baseline.as_ref().and_then(|b| b.items.get(id)) {
                    if cal.work_between(bf, finish) > 0 {
                        late.push(json!({"reason": "baseline", "date": format_instant(bf)}));
                        notes.push(t(lang, "week.n.after_baseline").replace("{date}", &day_text(lang, bf, true)));
                    }
                }
            }
            if let Some(dl) = it.deadline.filter(|dl| finish > *dl) {
                late.push(json!({"reason": "deadline", "date": format_instant(dl)}));
                notes.push(t(lang, "week.n.after_deadline").replace("{date}", &day_text(lang, dl, true)));
            }
        }
        // What it waits for: an unfinished FS predecessor or an unstarted SS one.
        let mut waiting: Vec<Value> = vec![];
        if !started && !fin {
            for l in plan.links.iter().filter(|l| l.to == id && !l.info) {
                if idx.get(l.from.as_str()).is_some_and(|p| p.external) {
                    continue;
                }
                let open = match l.kind {
                    LinkType::FS => !is_done(&l.from),
                    LinkType::SS => !is_started(&l.from),
                    _ => false,
                };
                if open && !waiting.iter().any(|w| w["id"] == l.from.as_str()) {
                    waiting.push(json!({"id": l.from, "name": name(&l.from)}));
                }
            }
        }
        let blocked = match raw.get(id).and_then(|v| v.get("blocked")) {
            Some(Value::String(r)) => Some(r.trim().to_string()),
            Some(Value::Bool(true)) => Some(String::new()),
            _ => None,
        };
        let status = if fin {
            Status::Done
        } else if blocked.is_some() {
            Status::Blocked
        } else if !late.is_empty() {
            Status::Late
        } else if started {
            Status::InProgress
        } else if !waiting.is_empty() {
            Status::Waiting
        } else {
            Status::NotStarted
        };
        // One line that says what matters, in the language: blocked reason, why late, what it waits for, when it ends.
        let note = match status {
            Status::Done => t(lang, "week.n.done").replace("{date}", &day_text(lang, it.actual_finish.unwrap_or(finish), true)),
            Status::Blocked => match blocked.as_deref() {
                Some(r) if !r.is_empty() => r.to_string(),
                _ => t(lang, "week.n.blocked"),
            },
            Status::Late => notes.join(" · "),
            Status::InProgress => t(lang, "week.n.finishes").replace("{date}", &day_text(lang, finish, true)),
            Status::Waiting => t(lang, "week.n.waits").replace("{list}", &waiting.iter().filter_map(|w| w["name"].as_str()).collect::<Vec<_>>().join(", ")),
            Status::NotStarted => t(lang, "week.n.starts").replace("{date}", &day_text(lang, start, false)),
        };
        let phase = it.parent.as_deref().map(|p| json!({"id": p, "name": name(p)}));
        let (who, source) = responsible(it);
        let mut v = json!({
            "id": id,
            "row": row.get(id).copied(),
            "name": name(id),
            "type": if it.kind == Kind::Milestone { "milestone" } else { "task" },
            "phase": phase,
            "week": wk,
            "status": status.as_str(),
            "note": note,
            "responsible": who.as_ref().map(|r| json!({"id": r, "name": res_name.get(r.as_str()).copied().unwrap_or(r)})),
            "responsibleSource": source,
            "assigned": assigned(id).iter().map(|r| json!({"id": r, "name": res_name.get(r.as_str()).copied().unwrap_or(r)})).collect::<Vec<_>>(),
            "percentComplete": if fin { 100 } else { it.percent },
            "start": format_instant(start),
            "finish": format_instant(finish),
            "critical": s.critical.iter().any(|c| c == id),
        });
        if !late.is_empty() {
            v["late"] = json!(late);
        }
        if !waiting.is_empty() {
            v["waitingFor"] = json!(waiting);
        }
        if let Some(b) = blocked {
            v["blocked"] = json!(b);
        }
        if let Some(&(_, bf)) = plan.baseline.as_ref().and_then(|b| b.items.get(id)) {
            v["baselineFinish"] = json!(format_instant(bf));
        }
        if let Some(dl) = it.deadline {
            v["deadline"] = json!(format_instant(dl));
        }
        rows.push((wk, row.get(id).copied().unwrap_or(usize::MAX), v));
    }
    rows.sort_by_key(|r| (r.0, r.1));
    let items: Vec<Value> = rows.into_iter().map(|r| r.2).collect();

    // People in plan order with their items, once as responsible (`owners`) and once as who does the work
    // (`workers`); then the items without one.
    let group = |of: &dyn Fn(&Value, &str) -> bool| -> Vec<Value> {
        let mut out = vec![];
        for r in &plan.resources {
            let mine: Vec<Value> = items.iter().filter(|i| of(i, &r.id)).map(|i| i["id"].clone()).collect();
            if mine.is_empty() {
                continue;
            }
            let email = doc["resources"].as_array().into_iter().flatten().find(|x| x["id"] == r.id.as_str()).and_then(|x| x["email"].as_str());
            out.push(json!({"id": r.id, "name": res_name[r.id.as_str()], "email": email, "items": mine}));
        }
        out
    };
    let owners = group(&|i, r| i["responsible"]["id"] == r);
    let workers = group(&|i, r| i["assigned"].as_array().is_some_and(|a| a.iter().any(|x| x["id"] == r)));
    let ids = |f: &dyn Fn(&Value) -> bool| -> Vec<Value> { items.iter().filter(|i| f(i)).map(|i| i["id"].clone()).collect() };
    let without_owner = ids(&|i| i["responsible"].is_null());
    let without_worker = ids(&|i| i["assigned"].as_array().is_some_and(Vec::is_empty));
    let list: Vec<Value> = (0..weeks as i64).map(|k| json!({"index": k, "from": ymd(first + 7 * k), "to": ymd(first + 7 * k + 6)})).collect();
    Ok(json!({
        "reference": format_instant(reference),
        "basis": basis,
        "weeks": list,
        "items": items,
        "owners": owners,
        "withoutOwner": without_owner,
        "workers": workers,
        "withoutWorker": without_worker,
    }))
}

/// Base64 for an encoded e-mail subject (RFC 2047).
pub(crate) fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(bytes.len() * 4 / 3 + 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        o.push(T[(n >> 18) as usize & 63] as char);
        o.push(T[(n >> 12) as usize & 63] as char);
        o.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        o.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    o
}

/// Display name without characters that would break an address header.
pub(crate) fn header_name(s: &str) -> String {
    s.chars().filter(|c| !matches!(c, '"' | '<' | '>' | '\r' | '\n' | ',' | ';')).collect::<String>().trim().to_string()
}

/// Whom a weekly e-mail is for: who answers for the items (it says who does each one) or who does the work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Owner,
    Worker,
}

impl Role {
    pub fn parse(s: &str) -> Option<Role> {
        match s {
            "owner" | "responsible" | "responsable" | "verantwortlich" => Some(Role::Owner),
            "worker" | "resource" | "recurso" | "ressource" => Some(Role::Worker),
            _ => None,
        }
    }
}

/// Weekly e-mail draft for one person (`.eml`, §7.14): one message with all their items, grouped by what
/// they need to know. `None` when the person has nothing in the shown weeks. It is a draft (`X-Unsent: 1`):
/// a mail program opens it ready to review and send; nothing is sent from here.
pub fn eml(doc: &Value, overview: &Value, person: &str, role: Role, lang: Lang) -> Option<String> {
    let list = if role == Role::Owner { "owners" } else { "workers" };
    let p = overview[list].as_array()?.iter().find(|p| p["id"] == person)?;
    let mine: BTreeSet<&str> = p["items"].as_array()?.iter().filter_map(Value::as_str).collect();
    let items: Vec<&Value> = overview["items"].as_array()?.iter().filter(|i| i["id"].as_str().is_some_and(|id| mine.contains(id))).collect();
    if items.is_empty() {
        return None;
    }
    let pname = p["name"].as_str().unwrap_or(person);
    let plan = doc["project"]["name"].as_str().filter(|n| !n.trim().is_empty()).or(doc["project"]["id"].as_str()).unwrap_or("Hitos");
    let from = overview["weeks"][0]["from"].as_str().and_then(crate::calendar::parse_instant).map_or(0, |x| x.0);
    let week_of = day_text(lang, from, false);
    let line = |i: &Value| {
        let mut s = format!("- {}", i["name"].as_str().unwrap_or(""));
        if let Some(ph) = i["phase"]["name"].as_str() {
            s.push_str(&format!(" ({ph})"));
        }
        // Whoever follows the items wants to know who does each one.
        let who: Vec<&str> = i["assigned"].as_array().into_iter().flatten().filter_map(|x| x["name"].as_str()).collect();
        if role == Role::Owner && !who.is_empty() {
            s.push_str(&format!(" [{}]", who.join(", ")));
        }
        if let Some(n) = i["note"].as_str().filter(|n| !n.is_empty()) {
            s.push_str(&format!(": {n}"));
        }
        if !matches!(i["status"].as_str(), Some("done" | "notStarted" | "waiting")) && i["type"] == "task" {
            s.push_str(&format!(" · {} %", i["percentComplete"]));
        }
        s
    };
    // Sections, in the order a person needs them; an item is in the first one that fits.
    type Pick = fn(&Value) -> bool;
    let sections: [(&str, Pick); 6] = [
        ("week.e.late", |i| i["status"] == "late"),
        ("week.e.blocked", |i| i["status"] == "blocked"),
        ("week.e.in_progress", |i| i["status"] == "inProgress"),
        ("week.e.this_week", |i| i["week"].as_i64().unwrap_or(0) <= 0 && matches!(i["status"].as_str(), Some("notStarted" | "waiting"))),
        ("week.e.next", |i| i["week"].as_i64().unwrap_or(0) >= 1 && i["status"] != "done"),
        ("week.e.done", |i| i["status"] == "done"),
    ];
    let mut used: BTreeSet<&str> = BTreeSet::new();
    let mut body = vec![t(lang, "week.e.hello").replace("{name}", pname), String::new()];
    let (intro, subj) = if role == Role::Owner { ("week.e.intro_owner", "week.e.subject_owner") } else { ("week.e.intro", "week.e.subject") };
    body.push(t(lang, intro).replace("{plan}", plan).replace("{week}", &week_of));
    for (key, pick) in sections {
        let list: Vec<&&Value> = items.iter().filter(|i| pick(i) && !used.contains(i["id"].as_str().unwrap_or(""))).collect();
        if list.is_empty() {
            continue;
        }
        body.push(String::new());
        body.push(t(lang, key));
        for i in list {
            used.insert(i["id"].as_str().unwrap_or(""));
            body.push(line(i));
        }
    }
    body.push(String::new());
    body.push(t(lang, "week.e.reply"));
    let subject = t(lang, subj).replace("{plan}", plan).replace("{week}", &week_of);
    let mut out = String::new();
    if let Some(mail) = p["email"].as_str().filter(|m| m.contains('@') && !m.contains(['\r', '\n', '<', '>'])) {
        out.push_str(&format!("To: \"{}\" <{}>\r\n", header_name(pname), mail.trim()));
    }
    out.push_str(&format!("Subject: =?UTF-8?B?{}?=\r\n", base64(subject.as_bytes())));
    out.push_str("MIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: 8bit\r\nX-Unsent: 1\r\n\r\n");
    out.push_str(&body.join("\r\n"));
    out.push_str("\r\n");
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::parse_plan;
    use crate::schedule::Options;

    fn calc(doc: &Value) -> Schedule {
        schedule(parse_plan(doc).0.unwrap(), Options::default()).unwrap()
    }

    fn plan() -> Value {
        json!({"hitos": "0.1", "project": {"id": "p", "name": "Oficina", "start": "2026-11-23", "calendar": "std", "statusDate": "2026-11-26"},
            "calendars": [{"id": "std", "workdays": [1,2,3,4,5], "shifts": ["08:00-12:00", "13:00-17:00"]}],
            "resources": [{"id": "ana", "name": "Ana", "email": "ana@example.com"}, {"id": "luis", "name": "Luis"}],
            "items": [
                {"id": "F", "type": "summary", "name": "Fase", "responsible": "ana"},
                {"id": "A", "type": "task", "name": "Planos", "parent": "F", "duration": "P2D", "actualStart": "2026-11-23", "actualFinish": "2026-11-24T17:00"},
                {"id": "B", "type": "task", "name": "Permiso", "parent": "F", "duration": "P4D", "actualStart": "2026-11-25", "percentComplete": 25},
                {"id": "C", "type": "task", "name": "Obra", "duration": "P3D", "blocked": "Falta el permiso"},
                {"id": "D", "type": "task", "name": "Pintura", "duration": "P2D"},
                {"id": "M", "type": "milestone", "name": "Entrega"}
            ],
            "links": [{"from": "A", "to": "B"}, {"from": "B", "to": "D"}, {"from": "D", "to": "M"}],
            "assignments": [{"task": "C", "resource": "luis"}, {"task": "D", "resource": "luis"}]})
    }

    #[test]
    fn estados_y_responsables() {
        let d = plan();
        let v = week(&d, &calc(&d), None, 2, Lang::Es).unwrap();
        let get = |id: &str| v["items"].as_array().unwrap().iter().find(|i| i["id"] == id).cloned().unwrap_or(Value::Null);
        assert_eq!(v["basis"], "statusDate");
        assert_eq!(v["weeks"][0]["from"], "2026-11-23");
        assert_eq!(get("A")["status"], "done");
        assert_eq!(get("B")["status"], "inProgress");
        assert_eq!(get("B")["responsible"]["id"], "ana");
        assert_eq!(get("B")["responsibleSource"], "phase");
        assert_eq!(get("C")["status"], "blocked");
        assert_eq!(get("C")["note"], "Falta el permiso");
        assert_eq!(get("C")["responsibleSource"], "none");
        assert_eq!(get("C")["responsible"], Value::Null);
        assert_eq!(get("C")["assigned"][0]["id"], "luis");
        // D waits for B, which is in progress; it is moved to next week by the status date.
        assert_eq!(get("D")["status"], "waiting");
        assert_eq!(get("D")["waitingFor"][0]["id"], "B");
        assert_eq!(v["owners"][0]["id"], "ana");
        assert_eq!(v["owners"].as_array().unwrap().len(), 1);
        assert_eq!(v["workers"][0]["id"], "luis");
        assert_eq!(v["workers"][0]["items"], json!(["C", "D"]));
        assert_eq!(v["withoutOwner"], json!(["C", "D", "M"]));
        assert_eq!(v["withoutWorker"], json!(["A", "B", "M"]));
    }

    #[test]
    fn sin_fecha_de_estado_usa_hoy() {
        let mut d = plan();
        d["project"].as_object_mut().unwrap().remove("statusDate");
        let s = calc(&d);
        assert!(week(&d, &s, None, 2, Lang::En).is_err());
        let day = crate::calendar::parse_instant("2026-11-30").unwrap().0 / MIN_PER_DAY;
        let v = week(&d, &s, Some(day), 1, Lang::En).unwrap();
        assert_eq!(v["basis"], "today");
        assert_eq!(v["weeks"][0]["from"], "2026-11-30");
        // C (3 days from Monday the 23rd, not started) should have finished: before the shown week.
        let c = v["items"].as_array().unwrap().iter().find(|i| i["id"] == "C").unwrap();
        assert_eq!(c["week"], -1);
        assert_eq!(c["status"], "blocked");
    }

    #[test]
    fn bloqueo_invalido() {
        let mut d = plan();
        d["items"][3]["blocked"] = json!(5);
        let (p, diags) = parse_plan(&d);
        assert!(p.is_none());
        assert!(diags.iter().any(|x| x.code == "HIT-E023" && x.path == "/items/3/blocked"));
    }

    #[test]
    fn borrador_de_correo() {
        let d = plan();
        let v = week(&d, &calc(&d), None, 2, Lang::Es).unwrap();
        let e = eml(&d, &v, "ana", Role::Owner, Lang::Es).unwrap();
        assert!(e.starts_with("To: \"Ana\" <ana@example.com>\r\n"), "{e}");
        assert!(e.contains("X-Unsent: 1"));
        assert!(e.contains("Permiso (Fase)"), "{e}");
        assert!(eml(&d, &v, "nadie", Role::Owner, Lang::Es).is_none());
        // Luis has no e-mail: no To line, the mail program asks for it.
        assert!(!eml(&d, &v, "luis", Role::Worker, Lang::Es).unwrap().contains("To:"));
        if std::env::var("HITOS_SHOW").is_ok() {
            println!("{e}
{}", serde_json::to_string_pretty(&v).unwrap());
        }
    }
}
