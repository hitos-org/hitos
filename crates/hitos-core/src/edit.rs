// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Editing actions turned into transactions: what the CLI and the viewer use.
//! Nothing here writes the plan; each function returns operations for `ops::apply`.

use crate::calendar::format_instant;
use crate::i18n::{Lang, Msg};
use crate::msg;
use crate::ops::{esc, op};
use crate::schedule::Schedule;
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// Predefined calendars for a new project.
pub fn calendar_preset(name: &str) -> Option<Value> {
    let (days, shifts): (Vec<i64>, Vec<&str>) = match name {
        "lun-vie-8-17" => (vec![1, 2, 3, 4, 5], vec!["08:00-12:00", "13:00-17:00"]),
        "lun-vie-7-16" => (vec![1, 2, 3, 4, 5], vec!["07:00-12:00", "13:00-16:00"]),
        "lun-sab-8-17" => (vec![1, 2, 3, 4, 5, 6], vec!["08:00-12:00", "13:00-17:00"]),
        "24x7" => (vec![1, 2, 3, 4, 5, 6, 7], vec!["00:00-24:00"]),
        _ => return None,
    };
    Some(json!({"id": name, "name": name, "workdays": days, "shifts": shifts}))
}

pub const PRESETS: [&str; 4] = ["lun-vie-8-17", "lun-vie-7-16", "lun-sab-8-17", "24x7"];

/// Document for a new project. The caller provides the id: the core does not generate randomness.
pub fn new_project(id: &str, name: &str, start: &str, calendar: &str) -> Result<Value, Msg> {
    let cal = calendar_preset(calendar).ok_or_else(|| msg!("edit.unknown_calendar_preset", name = calendar, options = PRESETS.join(", ")))?;
    crate::calendar::parse_instant(start).ok_or_else(|| msg!("edit.bad_start_date", value = start))?;
    Ok(json!({"hitos": "0.1", "project": {"id": id, "name": name, "start": start, "calendar": calendar},
        "calendars": [cal], "items": [], "links": []}))
}

/// Next free id with a prefix: T1, T2…
pub fn next_id(doc: &Value, prefix: &str) -> String {
    let mut used = std::collections::BTreeSet::new();
    for k in ["items", "resources", "triggers"] {
        for x in doc[k].as_array().into_iter().flatten() {
            if let Some(n) = x["id"].as_str().and_then(|s| s.strip_prefix(prefix)).and_then(|s| s.parse::<u64>().ok()) {
                used.insert(n);
            }
        }
    }
    format!("{prefix}{}", used.iter().next_back().map_or(1, |n| n + 1))
}

/// Duration typed by hand in English, Spanish or German (`3d`, `3 días`, `3 days`, `3 Tage`, `3T`, `4h`,
/// `4 Std.`, `2sem`, `2w`, `2 Wochen`, `30m`, `30 min`, or ISO) → ISO 8601.
pub fn duration_text(s: &str) -> Result<String, Msg> {
    let t = s.trim().to_lowercase().replace(',', ".");
    if t.starts_with('p') || t.starts_with("-p") {
        return Ok(t.to_uppercase());
    }
    let (neg, t) = match t.strip_prefix('-') {
        Some(r) => ("-", r.trim().to_string()),
        None => ("", t.trim_start_matches('+').trim().to_string()),
    };
    let split = t.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(t.len());
    let (num, unit) = t.split_at(split);
    let n: f64 = num.parse().map_err(|_| msg!("diag.bad_duration", value = s))?;
    let minutes = match unit.trim().trim_end_matches('.') {
        "" | "d" | "dia" | "día" | "dias" | "días" | "day" | "days" | "t" | "tag" | "tage" | "tagen" => return Ok(days_iso(neg, n)),
        "sem" | "semana" | "semanas" | "w" | "wk" | "wks" | "week" | "weeks" | "wo" | "woche" | "wochen" => return Ok(days_iso(neg, n * 5.0)),
        "h" | "hora" | "horas" | "hr" | "hrs" | "hour" | "hours" | "std" | "stunde" | "stunden" => n * 60.0,
        "m" | "min" | "mins" | "minuto" | "minutos" | "minute" | "minutes" | "minuten" => n,
        u => return Err(msg!("edit.unknown_unit", text = format!("{s:?}"), unit = u)),
    };
    let m = minutes.round() as i64;
    Ok(match (m / 60, m % 60) {
        (0, mm) => format!("{neg}PT{mm}M"),
        (h, 0) => format!("{neg}PT{h}H"),
        (h, mm) => format!("{neg}PT{h}H{mm}M"),
    })
}

fn days_iso(neg: &str, d: f64) -> String {
    if d.fract() == 0.0 {
        format!("{neg}P{}D", d as i64)
    } else {
        // Fraction of a day: in hours of an 8 h workday; the engine converts it with the calendar.
        let m = (d * 480.0).round() as i64;
        format!("{neg}PT{}H{}M", m / 60, m % 60).replace("H0M", "H")
    }
}

/// A predecessor: id, type and lag (ISO or percentage).
#[derive(Debug, PartialEq)]
pub struct Pred {
    pub id: String,
    pub kind: String,
    pub lag: Option<String>,
}

/// Predecessors column with MS Project syntax: `T2FS+2d; T3SS; 5FF-1d; T7+50%`.
/// A number is a row number (`computed.items[id].row`: outline order, 1 = first row),
/// like the column the interfaces show; if there is no such row, it is tried as an id.
pub fn parse_predecessors(doc: &Value, text: &str) -> Result<Vec<Pred>, Msg> {
    let items: Vec<&str> = doc["items"].as_array().into_iter().flatten().filter_map(|x| x["id"].as_str()).collect();
    let rows = crate::model::outline_order(doc);
    let mut out = vec![];
    for tok in text.split([';', ',']).map(str::trim).filter(|t| !t.is_empty()) {
        // The lag starts at a sign followed by a digit: a key like `piezas-en-obra` contains hyphens.
        let b = tok.as_bytes();
        let at = (1..b.len()).find(|&i| matches!(b[i], b'+' | b'-') && b[i + 1..].iter().find(|c| **c != b' ').is_some_and(u8::is_ascii_digit));
        let (head, lag) = match at {
            Some(i) => (tok[..i].trim(), Some(tok[i..].trim())),
            None => (tok, None),
        };
        let upper = head.to_uppercase();
        let (id, kind) = match ["FS", "SS", "FF", "SF"].iter().find(|k| upper.ends_with(*k) && head.len() > 2) {
            Some(k) => (head[..head.len() - 2].trim(), k.to_string()),
            None => (head, "FS".to_string()),
        };
        let id = resolve(doc, &items, &rows, id)?;
        let lag = match lag {
            None => None,
            Some(l) if l.ends_with('%') => Some(l.trim_start_matches('+').replace(' ', "")),
            Some(l) => Some(duration_text(l)?),
        };
        out.push(Pred { id, kind, lag });
    }
    Ok(out)
}

/// An item typed by hand: a number is a row (`computed.items[id].row`); if there is no such row, an id.
/// An item from another plan (`proyecto#clave`, `proyecto:id` or its row, which follows our own) is
/// returned as `proyecto#clave`: only what that plan publishes can be linked (§5.5).
fn resolve(doc: &Value, items: &[&str], rows: &[&str], text: &str) -> Result<String, Msg> {
    let row = text.parse::<usize>().ok().filter(|_| text.bytes().all(|b| b.is_ascii_digit()));
    if let Some((p, k)) = text.split_once('#') {
        let r = reference_of(doc, p).ok_or_else(|| msg!("edit.no_reference", project = p))?;
        let known = r["cache"]["items"].as_array().into_iter().flatten().any(|i| i["publish"]["key"] == k);
        return if known { Ok(text.to_string()) } else { Err(msg!("edit.unknown_key", project = p, key = k)) };
    }
    match row.and_then(|n| rows.get(n.wrapping_sub(1))) {
        Some(r) => Ok(r.to_string()),
        None if items.contains(&text) => Ok(text.to_string()),
        None => {
            // A row from another plan: scheduling numbers its items after our own.
            let all = crate::reference::calculable(doc);
            let order = crate::model::outline_order(&all);
            let ext = match row {
                Some(n) => order.get(n.wrapping_sub(1)).copied(),
                None => Some(text),
            };
            match ext {
                Some(x) if x.contains(':') || reference_of(doc, x).is_some() => external_key(doc, x),
                _ if row.is_some() => Err(msg!("edit.no_row", row = text)),
                _ => Err(msg!("edit.no_task", id = text)),
            }
        }
    }
}

fn reference_of<'a>(doc: &'a Value, project: &str) -> Option<&'a Value> {
    doc["references"].as_array().into_iter().flatten().find(|r| r["id"] == project)
}

/// `proyecto:id` → `proyecto#clave` if that item is published; otherwise `proyecto:id` as is
/// (any visible item can be depended on, with a warning, §5.5).
fn external_key(doc: &Value, x: &str) -> Result<String, Msg> {
    let (p, id) = x.split_once(':').unwrap_or((x, ""));
    let r = reference_of(doc, p).ok_or_else(|| msg!("edit.no_reference", project = p))?;
    let it = r["cache"]["items"].as_array().into_iter().flatten().find(|i| i["id"] == id && i["gone"] != true);
    match it {
        Some(i) => Ok(i["publish"]["key"].as_str().map_or_else(|| format!("{p}:{id}"), |k| format!("{p}#{k}"))),
        None => Err(msg!("edit.not_published", id = x, project = p)),
    }
}

/// Id of an item written as a row number or as an id (`3` or `T3`).
pub fn item_ref(doc: &Value, text: &str) -> Result<String, Msg> {
    let items: Vec<&str> = doc["items"].as_array().into_iter().flatten().filter_map(|x| x["id"].as_str()).collect();
    resolve(doc, &items, &crate::model::outline_order(doc), text.trim())
}

/// Replaces all predecessors of a task.
pub fn set_predecessors(doc: &Value, task: &str, text: &str) -> Result<Vec<Value>, Msg> {
    let preds = parse_predecessors(doc, text)?;
    let mut ops: Vec<Value> = doc["links"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|l| l["to"] == task)
        .map(|l| op("remove", &format!("/links/{}/{}", esc(l["from"].as_str().unwrap_or("")), esc(task)), None))
        .collect();
    for p in preds {
        let mut v = json!({"type": p.kind});
        if let Some(l) = p.lag {
            v["lag"] = json!(l);
        }
        ops.push(op("add", &format!("/links/{}/{}", esc(&p.id), esc(task)), Some(v)));
        ops.extend(auto_publish(doc, task, &p.id, false));
    }
    Ok(ops)
}

/// Replaces all successors of a task: MS Project's "Successors" column, with the same
/// syntax as predecessors (`5FS+2d; 7SS`); type and lag are those of each link.
pub fn set_successors(doc: &Value, task: &str, text: &str) -> Result<Vec<Value>, Msg> {
    let succs = parse_predecessors(doc, text)?;
    let mut ops: Vec<Value> = doc["links"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|l| l["from"] == task)
        .map(|l| op("remove", &format!("/links/{}/{}", esc(task), esc(l["to"].as_str().unwrap_or(""))), None))
        .collect();
    for s in succs {
        let mut v = json!({"type": s.kind});
        if let Some(l) = s.lag {
            v["lag"] = json!(l);
        }
        ops.push(op("add", &format!("/links/{}/{}", esc(task), esc(&s.id)), Some(v)));
        ops.extend(auto_publish(doc, task, &s.id, true));
    }
    Ok(ops)
}

/// Lag typed by hand: `2d`, `+2d`, `-1d` (lead), `4h`, `50%`, `-25%` → value of `lag`;
/// empty or `0` → no lag (`None`).
pub fn lag_text(s: &str) -> Result<Option<String>, Msg> {
    let t = s.trim().replace(' ', "").replace('−', "-");
    if t.is_empty() || t == "0" || t == "+0" || t == "-0" {
        return Ok(None);
    }
    if let Some(p) = t.strip_suffix('%') {
        let n: f64 = p.trim_start_matches('+').parse().map_err(|_| msg!("diag.bad_lag", value = s))?;
        return Ok((n != 0.0).then(|| t.trim_start_matches('+').to_string()));
    }
    let iso = duration_text(&t)?;
    Ok((crate::calendar::parse_duration(&iso, 480) != Some(0)).then_some(iso))
}

/// Creates or changes a link `from` → `to`: type (`FS`, `SS`, `FF`, `SF`) and lag (`lag_text`).
/// Anything not given is kept; a new link is FS with no lag.
/// `from` and `to` also accept row numbers (`item_ref`).
pub fn set_link(doc: &Value, from: &str, to: &str, kind: Option<&str>, lag: Option<&str>) -> Result<Vec<Value>, Msg> {
    let (from, to) = (&item_ref(doc, from)?, &item_ref(doc, to)?);
    let (from, to) = (from.as_str(), to.as_str());
    if from == to {
        return Err(msg!("edit.self_link"));
    }
    let kind = match kind.map(|k| k.trim().to_uppercase()) {
        None => None,
        Some(k) if ["FS", "SS", "FF", "SF"].contains(&k.as_str()) => Some(k),
        Some(k) => return Err(msg!("edit.bad_link_type", value = k)),
    };
    let lag = lag.map(lag_text).transpose()?;
    let path = format!("/links/{}/{}", esc(from), esc(to));
    let cur = doc["links"].as_array().into_iter().flatten().find(|l| l["from"] == from && l["to"] == to);
    let Some(cur) = cur else {
        let mut v = json!({"type": kind.unwrap_or_else(|| "FS".into())});
        if let Some(Some(l)) = lag {
            v["lag"] = json!(l);
        }
        let mut ops = vec![op("add", &path, Some(v))];
        if to.contains('#') || to.split_once(':').is_some_and(|(p, _)| reference_of(doc, p).is_some()) {
            ops.extend(auto_publish(doc, from, to, true));
        } else {
            ops.extend(auto_publish(doc, to, from, false));
        }
        return Ok(ops);
    };
    let mut ops = vec![];
    if let Some(k) = kind.filter(|k| cur["type"].as_str().unwrap_or("FS") != k) {
        ops.push(op("replace", &format!("{path}/type"), Some(json!(k))));
    }
    match lag {
        Some(Some(l)) if cur["lag"].as_str() != Some(l.as_str()) => ops.push(op("replace", &format!("{path}/lag"), Some(json!(l)))),
        Some(None) if cur.get("lag").is_some() => ops.push(op("remove", &format!("{path}/lag"), None)),
        _ => {}
    }
    Ok(ops)
}

fn find<'a>(doc: &'a Value, id: &str) -> Option<(usize, &'a Value)> {
    doc["items"].as_array()?.iter().enumerate().find(|(_, x)| x["id"] == id)
}

/// A new item: type (`task`, `milestone`, `summary`), name and duration typed by hand (`3d`).
#[derive(Debug, Default)]
pub struct NewItem<'a> {
    pub kind: &'a str,
    pub name: Option<&'a str>,
    pub duration: Option<&'a str>,
}

/// Where new items go.
#[derive(Debug, Clone, Copy)]
pub enum Place<'a> {
    /// At the end of the plan, at the top level.
    End,
    /// Below the given one: inside it if it is a summary task (at the end), beside it otherwise.
    After(&'a str),
    /// Beside it, right after it and everything it contains (same level, same summary task).
    Below(&'a str),
    /// Beside it, right before (same level, same summary task): MS Project's Insert key.
    Before(&'a str),
}

/// Adds one or more consecutive items (pasting several lines, quick entry). None is linked:
/// new tasks last 1 d (or the given duration) and start as soon as possible.
/// Ids follow each prefix's numbering (`T`, `M`, `F`). Returns the ids and the operations.
/// `lang` is the language of the default names («Nueva tarea»).
pub fn add_items(doc: &Value, list: &[NewItem], at: Place, lang: Lang) -> Result<(Vec<String>, Vec<Value>), Msg> {
    if list.is_empty() {
        return Err(msg!("edit.nothing_to_add"));
    }
    let item = |id: &str| find(doc, id).map(|(_, x)| x).ok_or_else(|| msg!("edit.not_found", id = id));
    let (parent, mut pos): (Option<Value>, Option<(&str, String)>) = match at {
        Place::End => (None, None),
        Place::After(x) => {
            let it = item(x)?;
            if it["type"] == "summary" {
                (Some(json!(x)), None)
            } else {
                (it.get("parent").cloned(), Some(("after", x.to_string())))
            }
        }
        Place::Below(x) => (item(x)?.get("parent").cloned(), Some(("after", x.to_string()))),
        Place::Before(x) => (item(x)?.get("parent").cloned(), Some(("before", x.to_string()))),
    };
    let mut next: std::collections::BTreeMap<&str, u64> = Default::default();
    let (mut ids, mut ops) = (vec![], vec![]);
    for n in list {
        let (prefix, name) = match n.kind {
            "task" | "" => ("T", crate::i18n::t(lang, "edit.new_task")),
            "milestone" => ("M", crate::i18n::t(lang, "edit.new_milestone")),
            "summary" => ("F", crate::i18n::t(lang, "edit.new_phase")),
            k => return Err(msg!("edit.unknown_type", value = k)),
        };
        let num = *next.entry(prefix).or_insert_with(|| next_id(doc, prefix)[prefix.len()..].parse().unwrap_or(1));
        next.insert(prefix, num + 1);
        let id = format!("{prefix}{num}");
        let kind = if n.kind.is_empty() { "task" } else { n.kind };
        let name = n.name.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(&name);
        let mut v = json!({"id": id, "type": kind, "name": name});
        match (kind, n.duration.map(str::trim).filter(|s| !s.is_empty())) {
            ("task", Some(d)) => v["duration"] = json!(duration_text(d)?),
            ("task", None) => v["duration"] = json!("P1D"),
            _ => {}
        }
        if let Some(p) = parent.as_ref().filter(|p| !p.is_null()) {
            v["parent"] = p.clone();
        }
        let mut o = op("add", "/items/-", Some(v));
        if let Some((k, x)) = &pos {
            o[*k] = json!(x);
        }
        // The following ones go after the previous one.
        pos = Some(("after", id.clone()));
        ops.push(o);
        ids.push(id);
    }
    Ok((ids, ops))
}

/// MS Project's «Link Tasks»: joins the items in an FS chain in row order.
/// A summary task containing another selected one is skipped (it cannot depend on what it contains);
/// existing links are kept as they are.
pub fn chain(doc: &Value, ids: &[&str]) -> Result<Vec<Value>, Msg> {
    for id in ids {
        find(doc, id).ok_or_else(|| msg!("edit.no_task", id = id))?;
    }
    let parent = |id: &str| find(doc, id).and_then(|(_, x)| x["parent"].as_str().map(String::from));
    let inside = |a: &str, b: &str| {
        // Is `b` inside `a`?
        let mut cur = parent(b);
        let mut n = 0;
        while let Some(p) = cur {
            if p == a || n > 1000 {
                return p == a;
            }
            cur = parent(&p);
            n += 1;
        }
        false
    };
    let order = crate::model::outline_order(doc);
    let mut sel: Vec<&str> = order.iter().copied().filter(|r| ids.contains(r)).collect();
    sel.dedup();
    let keep: Vec<&str> = sel.iter().copied().filter(|a| !sel.iter().any(|b| b != a && inside(a, b))).collect();
    if keep.len() < 2 {
        return Err(msg!("edit.chain_two"));
    }
    let links: Vec<&Value> = doc["links"].as_array().into_iter().flatten().collect();
    let mut ops = vec![];
    for w in keep.windows(2) {
        let (a, b) = (w[0], w[1]);
        if !links.iter().any(|l| l["from"] == a && l["to"] == b) {
            ops.push(op("add", &format!("/links/{}/{}", esc(a), esc(b)), Some(json!({"type": "FS"}))));
        }
    }
    Ok(ops)
}

/// MS Project's «Unlink Tasks»: removes the links among the selected; with only one, all of its links.
pub fn unchain(doc: &Value, ids: &[&str]) -> Result<Vec<Value>, Msg> {
    for id in ids {
        find(doc, id).ok_or_else(|| msg!("edit.no_task", id = id))?;
    }
    let has = |v: &Value| v.as_str().is_some_and(|s| ids.contains(&s));
    Ok(doc["links"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|l| if ids.len() == 1 { has(&l["from"]) || has(&l["to"]) } else { has(&l["from"]) && has(&l["to"]) })
        .map(|l| op("remove", &format!("/links/{}/{}", esc(l["from"].as_str().unwrap_or("")), esc(l["to"].as_str().unwrap_or(""))), None))
        .collect())
}

/// Indent: the item moves inside the previous one at its level, which becomes a summary task if it was a task.
pub fn indent(doc: &Value, id: &str) -> Result<Vec<Value>, Msg> {
    let items = doc["items"].as_array().ok_or_else(|| msg!("edit.no_items"))?;
    let (i, it) = find(doc, id).ok_or_else(|| msg!("edit.not_found", id = id))?;
    let prev = items[..i].iter().rev().find(|x| x["parent"] == it["parent"]).ok_or_else(|| msg!("edit.no_previous"))?;
    let pid = prev["id"].as_str().unwrap_or("");
    let mut ops = vec![];
    make_summary(doc, prev, &mut ops);
    ops.push(op("replace", &format!("/items/{}/parent", esc(id)), Some(json!(pid))));
    Ok(ops)
}

/// A task that receives items becomes a summary task: it loses duration, progress, fixed cost and assignments.
fn make_summary(doc: &Value, it: &Value, ops: &mut Vec<Value>) {
    if it["type"] == "summary" {
        return;
    }
    let pid = it["id"].as_str().unwrap_or("");
    ops.push(op("replace", &format!("/items/{}/type", esc(pid)), Some(json!("summary"))));
    for f in ["duration", "constraint", "actualStart", "actualFinish", "percentComplete", "remainingDuration", "fixedCost"] {
        if it.get(f).is_some() {
            ops.push(op("remove", &format!("/items/{}/{f}", esc(pid)), None));
        }
    }
    for a in doc["assignments"].as_array().into_iter().flatten().filter(|a| a["task"] == pid) {
        ops.push(op("remove", &format!("/assignments/{}/{}", esc(pid), esc(a["resource"].as_str().unwrap_or(""))), None));
    }
}

/// Outdent: the item moves up one level and goes right after the summary task that contained it.
pub fn outdent(doc: &Value, id: &str) -> Result<Vec<Value>, Msg> {
    let (_, it) = find(doc, id).ok_or_else(|| msg!("edit.not_found", id = id))?;
    let parent = it["parent"].as_str().ok_or_else(|| msg!("edit.top_level", id = id))?;
    let (_, p) = find(doc, parent).ok_or_else(|| msg!("diag.missing_parent", id = parent))?;
    let mut m = op("move", &format!("/items/{}", esc(id)), None);
    m["parent"] = p.get("parent").cloned().unwrap_or(Value::Null);
    m["after"] = json!(parent);
    let mut ops = vec![m];
    emptied(doc, id, parent, &mut ops);
    Ok(ops)
}

/// Indent or outdent several rows at once, in a single transaction: each is computed on
/// the result of the previous one. Only the topmost selected count (those inside another
/// selected one move with it). Indent goes in row order; outdent in reverse, so they stay
/// in the same order after the summary task.
pub fn indent_many(doc: &Value, ids: &[&str], out: bool) -> Result<Vec<Value>, Msg> {
    for id in ids {
        find(doc, id).ok_or_else(|| msg!("edit.not_found", id = id))?;
    }
    let chosen: BTreeSet<&str> = ids.iter().copied().collect();
    let inside_chosen = |id: &str| {
        let mut p = find(doc, id).and_then(|(_, x)| x["parent"].as_str().map(String::from));
        while let Some(x) = p {
            if chosen.contains(x.as_str()) {
                return true;
            }
            p = find(doc, &x).and_then(|(_, y)| y["parent"].as_str().map(String::from));
        }
        false
    };
    let mut sel: Vec<String> = crate::model::outline_order(doc).into_iter().filter(|id| chosen.contains(id) && !inside_chosen(id)).map(String::from).collect();
    if out {
        sel.reverse();
    }
    let mut cur = doc.clone();
    let mut all = vec![];
    for id in &sel {
        let ops = if out { outdent(&cur, id)? } else { indent(&cur, id)? };
        cur = crate::ops::apply(&cur, &ops).map_err(|d| d.into_iter().next().map(|x| x.msg).unwrap_or_else(|| msg!("edit.no_items")))?;
        all.extend(ops);
    }
    Ok(all)
}

/// Paste copied rows (from the same plan or another): `rows` brings the items in row order, with their
/// original ids, and `links` and `assignments` those copied with them. Each row gets a new id; the
/// hierarchy and the links among the copies are kept; assignments too, if the resource exists in
/// this plan. Top-level ones go right below `below` (at its level), or at the end. Progress and
/// actuals are not copied: a copy is new work.
pub fn paste_rows(doc: &Value, rows: &[Value], links: &[Value], assignments: &[Value], below: Option<&str>) -> Result<(Vec<String>, Vec<Value>), Msg> {
    if rows.is_empty() {
        return Err(msg!("edit.nothing_to_add"));
    }
    let parent = match below {
        Some(b) => find(doc, b).ok_or_else(|| msg!("edit.not_found", id = b))?.1.get("parent").cloned().filter(|p| !p.is_null()),
        None => None,
    };
    let calendars: BTreeSet<&str> = doc["calendars"].as_array().into_iter().flatten().filter_map(|c| c["id"].as_str()).collect();
    let resources: BTreeSet<&str> = doc["resources"].as_array().into_iter().flatten().filter_map(|r| r["id"].as_str()).collect();
    let mut next: std::collections::BTreeMap<&str, u64> = Default::default();
    let mut map: std::collections::BTreeMap<String, String> = Default::default();
    let (mut ids, mut ops) = (vec![], vec![]);
    let mut last_top: Option<String> = below.map(String::from);
    for r in rows {
        let old = r["id"].as_str().unwrap_or("");
        let kind = r["type"].as_str().unwrap_or("task");
        let prefix = match kind {
            "milestone" => "M",
            "summary" => "F",
            _ => "T",
        };
        let num = *next.entry(prefix).or_insert_with(|| next_id(doc, prefix)[prefix.len()..].parse().unwrap_or(1));
        next.insert(prefix, num + 1);
        let id = format!("{prefix}{num}");
        map.insert(old.to_string(), id.clone());
        let mut v = json!({"id": id, "type": kind});
        for k in ["name", "duration", "constraint", "deadline", "notes", "fixedCost", "class", "color", "levelingDelay"] {
            if let Some(x) = r.get(k).filter(|x| !x.is_null()) {
                v[k] = x.clone();
            }
        }
        if let Some(c) = r["calendar"].as_str().filter(|c| calendars.contains(c)) {
            v["calendar"] = json!(c);
        }
        let mut o = op("add", "/items/-", None);
        match r["parent"].as_str().and_then(|p| map.get(p)) {
            Some(p) => v["parent"] = json!(p),
            None => {
                if let Some(p) = &parent {
                    v["parent"] = p.clone();
                }
                if let Some(a) = &last_top {
                    o["after"] = json!(a);
                }
                last_top = Some(id.clone());
            }
        }
        o["value"] = v;
        ops.push(o);
        ids.push(id);
    }
    for l in links {
        let (Some(f), Some(t)) = (l["from"].as_str().and_then(|x| map.get(x)), l["to"].as_str().and_then(|x| map.get(x))) else { continue };
        let mut v = l.clone();
        if let Some(o) = v.as_object_mut() {
            o.shift_remove("from");
            o.shift_remove("to");
        }
        ops.push(op("add", &format!("/links/{}/{}", esc(f), esc(t)), Some(v)));
    }
    for a in assignments {
        let Some(t) = a["task"].as_str().and_then(|x| map.get(x)) else { continue };
        if !a["resource"].as_str().is_some_and(|r| resources.contains(r)) {
            continue;
        }
        let r = a["resource"].as_str().unwrap_or("");
        let mut v = a.clone();
        if let Some(o) = v.as_object_mut() {
            o.shift_remove("task");
            o.shift_remove("resource");
        }
        ops.push(op("add", &format!("/assignments/{}/{}", esc(t), esc(r)), Some(v)));
    }
    Ok((ids, ops))
}

/// Recurring task, as in MS Project: a summary task with one task per occurrence, each with «Start No
/// Earlier Than» on its date. `every`: `day`, `week` or `month` (the same day of the month, or the last if it
/// does not exist), every `interval`; `count` occurrences (1-500) from `from`. Adds no scheduling rules: they
/// are normal tasks. Goes at the end of the plan or below `below`.
#[allow(clippy::too_many_arguments)]
pub fn add_recurring(doc: &Value, name: &str, duration: &str, every: &str, interval: u32, from: &str, count: u32, below: Option<&str>, lang: Lang) -> Result<(String, Vec<Value>), Msg> {
    use crate::calendar::{civil_from_days, days_from_civil, parse_instant};
    if !(1..=500).contains(&count) || interval == 0 {
        return Err(msg!("edit.bad_recurrence"));
    }
    let start = parse_instant(&date_text(from, lang)?).ok_or_else(|| msg!("edit.bad_recurrence"))?.0.div_euclid(1440);
    let dur = duration_text(duration)?;
    let name = if name.trim().is_empty() { crate::i18n::t(lang, "edit.new_task") } else { name.trim().to_string() };
    let (y0, m0, d0) = civil_from_days(start);
    let day_of = |k: i64| -> Option<i64> {
        let k = k * interval as i64;
        match every {
            "day" => Some(start + k),
            "week" => Some(start + 7 * k),
            "month" => {
                let m = m0 - 1 + k;
                let (y, m) = (y0 + m.div_euclid(12), m.rem_euclid(12) + 1);
                let last = days_from_civil(if m == 12 { y + 1 } else { y }, if m == 12 { 1 } else { m + 1 }, 1) - days_from_civil(y, m, 1);
                Some(days_from_civil(y, m, 1) + d0.min(last) - 1)
            }
            _ => None,
        }
    };
    let summary = next_id(doc, "F");
    let mut s = json!({"id": summary, "type": "summary", "name": name});
    if let Some(b) = below {
        let (_, it) = find(doc, b).ok_or_else(|| msg!("edit.not_found", id = b))?;
        if let Some(p) = it.get("parent").filter(|p| !p.is_null()) {
            s["parent"] = p.clone();
        }
    }
    let mut first = op("add", "/items/-", Some(s));
    if let Some(b) = below {
        first["after"] = json!(b);
    }
    let mut ops = vec![first];
    let base: u64 = next_id(doc, "T")[1..].parse().unwrap_or(1);
    for k in 0..count as i64 {
        let day = day_of(k).ok_or_else(|| msg!("edit.bad_recurrence"))?;
        let date = crate::calendar::format_instant(day * 1440)[..10].to_string();
        ops.push(op("add", "/items/-", Some(json!({"id": format!("T{}", base + k as u64), "type": "task", "name": format!("{name} {}", k + 1),
            "duration": dur, "parent": summary, "constraint": {"type": "SNET", "date": date}}))));
    }
    Ok((summary, ops))
}

/// Deadline typed by hand; empty removes it.
pub fn set_deadline(doc: &Value, id: &str, text: &str, lang: Lang) -> Result<Vec<Value>, Msg> {
    let (_, it) = find(doc, id).ok_or_else(|| msg!("edit.not_found", id = id))?;
    let path = format!("/items/{}/deadline", esc(id));
    if text.trim().is_empty() {
        return Ok(if it.get("deadline").is_some() { vec![op("remove", &path, None)] } else { vec![] });
    }
    Ok(vec![op("replace", &path, Some(json!(date_text(text, lang)?)))])
}

/// A summary task left without items becomes a task again, as in MS Project.
fn emptied(doc: &Value, id: &str, parent: &str, ops: &mut Vec<Value>) {
    let others = doc["items"].as_array().into_iter().flatten().any(|x| x["parent"] == parent && x["id"] != id);
    if !others {
        ops.push(op("replace", &format!("/items/{}/type", esc(parent)), Some(json!("task"))));
        ops.push(op("replace", &format!("/items/{}/duration", esc(parent)), Some(json!("P1D"))));
    }
}

/// Where a moved row ends up relative to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveTo {
    /// Right before, at its level.
    Before,
    /// Right after it and everything it contains, at its level.
    After,
    /// Inside, at the end of what it contains; if it was a task, it becomes a summary task (like indenting).
    Into,
}

/// Move a row (with everything it contains) relative to another: dragging rows in the viewer. An item
/// cannot go inside itself. Links store ids: only the row numbers change.
pub fn move_item(doc: &Value, id: &str, target: &str, to: MoveTo) -> Result<Vec<Value>, Msg> {
    move_items(doc, &[id], target, to)
}

/// Move several rows at once: they end up consecutive, in row order, where the first would go. Those
/// inside another selected one go with it. A summary task left empty becomes a task again.
pub fn move_items(doc: &Value, ids: &[&str], target: &str, to: MoveTo) -> Result<Vec<Value>, Msg> {
    for id in ids {
        find(doc, id).ok_or_else(|| msg!("edit.not_found", id = id))?;
    }
    let (_, t) = find(doc, target).ok_or_else(|| msg!("edit.not_found", id = target))?;
    let parent_of = |id: &str| find(doc, id).and_then(|(_, x)| x["parent"].as_str().map(String::from));
    // The selected one containing `x` (or `x` itself), if any.
    let holder = |x: &str| -> Option<String> {
        let mut cur = Some(x.to_string());
        let mut n = 0;
        while let Some(c) = cur {
            if ids.contains(&c.as_str()) {
                return Some(c);
            }
            n += 1;
            cur = parent_of(&c).filter(|_| n < 10_000);
        }
        None
    };
    if let Some(h) = holder(target) {
        return Err(msg!("edit.move_inside", id = h));
    }
    // Only the topmost ones, in row order: the rest go inside them.
    let sel: Vec<&str> = crate::model::outline_order(doc)
        .into_iter()
        .filter(|x| ids.contains(x) && parent_of(x).and_then(|p| holder(&p)).is_none())
        .collect();
    let mut ops = vec![];
    let parent = match to {
        MoveTo::Into => {
            make_summary(doc, t, &mut ops);
            json!(target)
        }
        _ => t.get("parent").cloned().unwrap_or(Value::Null),
    };
    for (k, id) in sel.iter().enumerate() {
        let mut m = op("move", &format!("/items/{}", esc(id)), None);
        m["parent"] = parent.clone();
        match (k, to) {
            (0, MoveTo::Before) => m["before"] = json!(target),
            (0, MoveTo::After) => m["after"] = json!(target),
            (0, MoveTo::Into) => {}
            _ => m["after"] = json!(sel[k - 1]),
        }
        ops.push(m);
    }
    // Summary tasks left without items: look at the result of the moves.
    let after = crate::ops::apply(doc, &ops).map_err(|_| msg!("edit.move_inside", id = sel.first().copied().unwrap_or("")))?;
    let mut olds: Vec<String> = sel.iter().filter_map(|x| parent_of(x)).filter(|p| parent != *p.as_str()).collect();
    olds.dedup();
    for old in olds {
        if !after["items"].as_array().into_iter().flatten().any(|x| x["parent"] == old.as_str()) {
            ops.push(op("replace", &format!("/items/{}/type", esc(&old)), Some(json!("task"))));
            ops.push(op("replace", &format!("/items/{}/duration", esc(&old)), Some(json!("P1D"))));
        }
    }
    Ok(ops)
}

/// Task progress. With a percentage and no actual start, the scheduled start is used (as MS Project does);
/// with 100 % and no actual finish, the scheduled finish. Dates are typed by hand (`date_text`); `-` in
/// actual start leaves the task not started and `-` in actual finish reopens it. `remaining` accepts `+2d` / `-1d`
/// (relative to what remains now). When the percentage changes, extra work done consumes the re-estimated
/// remaining duration (and less work gives it back): total work does not change, as in MS Project.
/// `lang` decides the day/month order of dates with slashes (`Lang::month_first`).
#[allow(clippy::too_many_arguments)]
pub fn progress(
    doc: &Value,
    s: &Schedule,
    id: &str,
    pct: Option<i64>,
    remaining: Option<&str>,
    start: Option<&str>,
    finish: Option<&str>,
    lang: Lang,
) -> Result<Vec<Value>, Msg> {
    let (_, it) = find(doc, id).ok_or_else(|| msg!("edit.not_found", id = id))?;
    if it["type"] == "summary" {
        return Err(msg!("edit.progress_summary"));
    }
    let n = s.nodes.get(id).ok_or_else(|| msg!("edit.no_dates", id = id))?;
    let item = plan_item(s, id)?;
    let mpd = s.plan.calendars[&item.calendar].minutes_per_day.max(1);
    let path = |f: &str| format!("/items/{}/{f}", esc(id));
    let mut ops = vec![];
    if start.is_some_and(is_clear) {
        for f in ["actualStart", "actualFinish", "percentComplete", "remainingDuration"] {
            if it.get(f).is_some() {
                ops.push(op("remove", &path(f), None));
            }
        }
        return Ok(ops);
    }
    let start = start.map(|x| date_text(x, lang)).transpose()?;
    let has_start = it.get("actualStart").is_some() || start.is_some();
    if let Some(v) = &start {
        ops.push(op("replace", &path("actualStart"), Some(json!(v))));
    }
    if let Some(p) = pct {
        if !(0..=100).contains(&p) {
            return Err(msg!("edit.percent_range"));
        }
        ops.push(op("replace", &path("percentComplete"), Some(json!(p))));
        if p > 0 && !has_start {
            ops.push(op("replace", &path("actualStart"), Some(json!(format_instant(n.es)))));
        }
        if p == 100 && finish.is_none() && it.get("actualFinish").is_none() {
            ops.push(op("replace", &path("actualFinish"), Some(json!(format_instant(n.ef)))));
        }
        // Going below 100 reopens the task: the actual finish would mark it finished (as in MS Project).
        if p < 100 && finish.is_none() && it.get("actualFinish").is_some() {
            ops.push(op("remove", &path("actualFinish"), None));
        }
        if let (None, Some(r), true) = (remaining, item.remaining, p < 100) {
            let done = |q: i64| (item.duration * q + 50) / 100;
            let left = (r - (done(p) - done(item.percent))).max(0);
            if left != r {
                ops.push(op("replace", &path("remainingDuration"), Some(json!(minutes_iso(left, mpd)))));
            }
        }
    }
    if let Some(r) = remaining {
        let m = remaining_minutes(s, id, r)?;
        ops.push(op("replace", &path("remainingDuration"), Some(json!(minutes_iso(m, mpd)))));
    }
    match finish {
        Some(v) if is_clear(v) => {
            if it.get("actualFinish").is_some() {
                ops.push(op("remove", &path("actualFinish"), None));
            }
        }
        Some(v) => {
            let d = date_text(v, lang)?;
            let st = match &start {
                Some(x) => x.clone(),
                None => it["actualStart"].as_str().map(String::from).unwrap_or_else(|| format_instant(n.es)),
            };
            check_order(&st, &d, it["type"] == "milestone")?;
            if !has_start {
                ops.push(op("replace", &path("actualStart"), Some(json!(st))));
            }
            ops.push(op("replace", &path("actualFinish"), Some(json!(d))));
            ops.push(op("replace", &path("percentComplete"), Some(json!(100))));
        }
        None => {}
    }
    Ok(ops)
}

// ---------- Dates typed by hand: start, finish, remaining and constraints ----------

fn is_clear(v: &str) -> bool {
    let t = v.trim();
    t.is_empty() || t == "-" || t.eq_ignore_ascii_case("nd") || t.eq_ignore_ascii_case("na")
}

fn plan_item<'a>(s: &'a Schedule, id: &str) -> Result<&'a crate::model::Item, Msg> {
    s.plan.items.iter().find(|i| i.id == id).ok_or_else(|| msg!("edit.not_found", id = id))
}

fn sin_tildes(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' => 'a',
            'é' | 'è' => 'e',
            'í' => 'i',
            'ó' | 'ö' => 'o',
            'ú' | 'ü' => 'u',
            c => c,
        })
        .collect()
}

/// Month written in letters in Spanish, English or German (`mar`, `marzo`, `March`, `März`, `Okt`) → 1–12.
fn month_word(w: &str) -> Option<i64> {
    let w = w.trim_end_matches('.');
    if w.chars().count() < 3 || !w.chars().all(char::is_alphabetic) {
        return None;
    }
    let k: String = w.chars().take(3).collect();
    Some(match k.as_str() {
        "ene" | "jan" => 1,
        "feb" => 2,
        "mar" => 3,
        "abr" | "apr" => 4,
        "may" | "mai" => 5,
        "jun" => 6,
        "jul" => 7,
        "ago" | "aug" => 8,
        "sep" | "set" => 9,
        "oct" | "okt" => 10,
        "nov" => 11,
        "dic" | "dec" | "dez" => 12,
        _ => return None,
    })
}

/// Date typed by hand → format text (`YYYY-MM-DD` or `YYYY-MM-DDTHH:MM`). Accepts `2027-03-10`,
/// `2027-03-10 14:00`, `2027-03-10T14:00`, `10/03/2027`, `10/03/27`, `10-03-2027`, `10.03.2027`,
/// `10 mar 2027`, `10 de marzo de 2027`, `10. März 2027`, `March 10, 2027`, `10 March 2027` and the
/// MS Project format `mié 10/03/27 14:00`. With slashes, the day comes before the month except in en-US
/// (`lang.month_first()`); with dots or hyphens, always day first. ISO is always valid.
/// A two-digit year is in the 21st century.
pub fn date_text(s: &str, lang: Lang) -> Result<String, Msg> {
    let bad = || msg!("edit.bad_date", value = s.trim(), example = crate::i18n::t(lang, if lang.month_first() { "edit.date_example_us" } else { "edit.date_example" }));
    let low = sin_tildes(&s.trim().to_lowercase());
    let mut toks: Vec<String> = low
        .split_whitespace()
        .filter(|t| !matches!(*t, "de" | "del" | "of" | "the"))
        .map(|t| t.trim_end_matches(',').to_string())
        .filter(|t| !t.is_empty())
        .collect();
    // ISO with T: 2027-03-10T14:00.
    if toks.len() == 1 && toks[0].len() > 11 && toks[0].as_bytes()[10] == b't' {
        let (d, t) = toks[0].split_at(10);
        toks = vec![d.to_string(), t[1..].to_string()];
    }
    let mut time = None;
    if toks.len() > 1 && toks.last().is_some_and(|t| t.contains(':')) {
        let t = toks.pop().unwrap_or_default();
        let (h, m) = t.split_once(':').ok_or_else(bad)?;
        let (h, m): (i64, i64) = (h.parse().map_err(|_| bad())?, m.parse().map_err(|_| bad())?);
        if !(0..=24).contains(&h) || !(0..60).contains(&m) || (h == 24 && m > 0) {
            return Err(bad());
        }
        time = Some((h, m));
    }
    // Leading weekday (`mié 10/03/27`, `Mon 3/10/27`): ignored; a month is not.
    if toks.len() > 1
        && toks[0].trim_end_matches(['.', ',']).chars().all(char::is_alphabetic)
        && (month_word(&toks[0]).is_none() || toks[1].trim_end_matches('.').contains(['/', '.', '-']))
        && toks[1].starts_with(|c: char| c.is_ascii_digit())
    {
        toks.remove(0);
    }
    let num = |t: &str| t.trim_end_matches('.').parse::<i64>().map_err(|_| bad());
    let (y, m, d) = match toks.as_slice() {
        [one] => {
            let slash = one.contains('/');
            let p: Vec<&str> = one.split(['/', '-', '.']).collect();
            match p.as_slice() {
                [a, b, c] if a.len() == 4 => (num(a)?, num(b)?, num(c)?),
                [a, b, c] if (c.len() == 4 || c.len() == 2) && slash && lang.month_first() => (num(c)?, num(a)?, num(b)?),
                [a, b, c] if c.len() == 4 || c.len() == 2 => (num(c)?, num(b)?, num(a)?),
                _ => return Err(bad()),
            }
        }
        // `10 mar 2027`, `10. März 2027` or `March 10 2027`.
        [a, b, y] => match (month_word(a), month_word(b)) {
            (None, Some(m)) => (num(y)?, m, num(a)?),
            (Some(m), None) => (num(y)?, m, num(b)?),
            _ => return Err(bad()),
        },
        _ => return Err(bad()),
    };
    let y = if (0..100).contains(&y) { 2000 + y } else { y };
    let out = format!("{y:04}-{m:02}-{d:02}");
    crate::calendar::parse_instant(&out).ok_or_else(bad)?;
    Ok(match time {
        Some((h, mi)) => format!("{out}T{h:02}:{mi:02}"),
        None => out,
    })
}

/// Start instant of a format date (no time = 00:00, which the engine moves to the first working minute).
fn start_at(d: &str) -> i64 {
    crate::calendar::parse_instant(d).map_or(0, |x| x.0)
}

/// Finish instant of a format date: no time = end of that day (§3.4).
fn finish_at(d: &str) -> i64 {
    crate::calendar::parse_instant(d).map_or(0, |(t, timed)| if timed { t } else { t + 1440 })
}

fn check_order(start: &str, finish: &str, milestone: bool) -> Result<(), Msg> {
    let (a, b) = (start_at(start), finish_at(finish));
    if b < a || (b == a && !milestone) {
        return Err(msg!("edit.finish_before_start", finish = finish, start = start));
    }
    Ok(())
}

/// Working minutes → ISO duration: whole days of the calendar's workday, or hours and minutes.
pub fn minutes_iso(m: i64, minutes_per_day: i64) -> String {
    let mpd = minutes_per_day.max(1);
    let neg = if m < 0 { "-" } else { "" };
    let m = m.abs();
    if m == 0 {
        return "PT0M".into();
    }
    if m % mpd == 0 {
        return format!("{neg}P{}D", m / mpd);
    }
    match (m / 60, m % 60) {
        (0, mm) => format!("{neg}PT{mm}M"),
        (h, 0) => format!("{neg}PT{h}H"),
        (h, mm) => format!("{neg}PT{h}H{mm}M"),
    }
}

/// `+2d` / `-1d` (relative to `current`) or `3d` (absolute) → working minutes.
fn relative_minutes(text: &str, current: i64, mpd: i64) -> Result<i64, Msg> {
    let t = text.trim();
    let sign = match t.chars().next() {
        Some('+') => 1,
        Some('-') | Some('−') => -1,
        _ => 0,
    };
    let body = t.trim_start_matches(['+', '-', '−']).trim();
    let iso = duration_text(body)?;
    let m = crate::calendar::parse_duration(&iso, mpd).ok_or_else(|| msg!("diag.bad_duration", value = text))?;
    let v = if sign == 0 { m } else { current + sign * m };
    if v < 0 {
        return Err(msg!("edit.negative_result", text = text, current = minutes_iso(current, mpd)));
    }
    Ok(v)
}

/// New duration of a task: `3d` or relative to the current one (`+2d`, `-1d`).
pub fn duration_change(s: &Schedule, id: &str, text: &str) -> Result<String, Msg> {
    let it = plan_item(s, id)?;
    let mpd = s.plan.calendars[&it.calendar].minutes_per_day.max(1);
    if !text.trim().starts_with(['+', '-', '−']) {
        return duration_text(text);
    }
    Ok(minutes_iso(relative_minutes(text, it.duration, mpd)?, mpd))
}

/// What will remain: absolute or relative to what remains now according to the engine (`Schedule::remaining`).
fn remaining_minutes(s: &Schedule, id: &str, text: &str) -> Result<i64, Msg> {
    let it = plan_item(s, id)?;
    let mpd = s.plan.calendars[&it.calendar].minutes_per_day.max(1);
    let cur = s.remaining(id).ok_or_else(|| msg!("edit.no_dates", id = id))?;
    relative_minutes(text, cur, mpd)
}

/// Remaining duration, like MS Project's «Remaining Duration»: `3d` or `+2d` («we need 2 more days»).
/// On a started task `remainingDuration` is written; not started, what remains is its duration and that
/// is what changes. Also returns a note for the editor.
pub fn remaining(doc: &Value, s: &Schedule, id: &str, text: &str) -> Result<(Vec<Value>, Option<Msg>), Msg> {
    let (_, it) = find(doc, id).ok_or_else(|| msg!("edit.not_found", id = id))?;
    match it["type"].as_str() {
        Some("summary") => return Err(msg!("edit.remaining_summary")),
        Some("milestone") => return Err(msg!("edit.remaining_milestone")),
        _ => {}
    }
    if it.get("actualFinish").is_some() {
        return Err(msg!("edit.finished_reopen", id = id));
    }
    let item = plan_item(s, id)?;
    let mpd = s.plan.calendars[&item.calendar].minutes_per_day.max(1);
    let m = remaining_minutes(s, id, text)?;
    let path = |f: &str| format!("/items/{}/{f}", esc(id));
    if it.get("actualStart").is_some() {
        return Ok((vec![op("replace", &path("remainingDuration"), Some(json!(minutes_iso(m, mpd))))], None));
    }
    if m == 0 {
        return Err(msg!("edit.unstarted_zero"));
    }
    Ok((vec![op("replace", &path("duration"), Some(json!(minutes_iso(m, mpd))))], Some(msg!("edit.note_unstarted_duration"))))
}

const CONSTRAINTS: [&str; 8] = ["ASAP", "ALAP", "SNET", "SNLT", "FNET", "FNLT", "MSO", "MFO"];

/// Name of a constraint as in MS Project, in the language: «Start No Earlier Than»,
/// «No comenzar antes del», «Anfang nicht früher als».
pub fn constraint_name(t: &str, lang: Lang) -> String {
    let key = match t {
        "ALAP" => "constraint.alap",
        "SNET" => "constraint.snet",
        "SNLT" => "constraint.snlt",
        "FNET" => "constraint.fnet",
        "FNLT" => "constraint.fnlt",
        "MSO" => "constraint.mso",
        "MFO" => "constraint.mfo",
        _ => "constraint.asap",
    };
    crate::i18n::t(lang, key)
}

/// Constraint typed by hand → value of `constraint` (`None` = ASAP, removed). Accepts `SNET 2027-03-10`,
/// `SNET:10/03/2027`, `MSO 10/03/2027 14:00`, `ALAP`, `ASAP`, `-` and the MS Project names in Spanish,
/// English and German (`no comenzar antes del 10/03/2027`, `Start No Earlier Than 03/10/2027`,
/// `Anfang nicht früher als 10.03.2027`, `debe finalizar el …`), plus `no antes del`, `no después del`.
pub fn constraint_text(text: &str, lang: Lang) -> Result<Option<Value>, Msg> {
    let t = sin_tildes(&text.trim().to_lowercase()).replace('ß', "ss");
    const NONE: [&str; 7] = ["asap", "lo antes posible", "ninguna", "as soon as possible", "none", "so fruh wie moglich", "keine"];
    if is_clear(&t) || NONE.contains(&t.as_str()) {
        return Ok(None);
    }
    if ["alap", "lo mas tarde posible", "as late as possible", "so spat wie moglich"].contains(&t.as_str()) {
        return Ok(Some(json!({"type": "ALAP"})));
    }
    // Longest first: «no comenzar antes» before «no antes».
    const ALIAS: [(&str, &str); 36] = [
        ("no comenzar antes", "SNET"),
        ("no empezar antes", "SNET"),
        ("no comenzar despues", "SNLT"),
        ("no empezar despues", "SNLT"),
        ("no finalizar antes", "FNET"),
        ("no terminar antes", "FNET"),
        ("no finalizar despues", "FNLT"),
        ("no terminar despues", "FNLT"),
        ("debe comenzar", "MSO"),
        ("debe empezar", "MSO"),
        ("debe finalizar", "MFO"),
        ("debe terminar", "MFO"),
        ("start no earlier than", "SNET"),
        ("start no later than", "SNLT"),
        ("finish no earlier than", "FNET"),
        ("finish no later than", "FNLT"),
        ("must start on", "MSO"),
        ("must finish on", "MFO"),
        ("not before", "SNET"),
        ("not after", "FNLT"),
        ("anfang nicht fruher als", "SNET"),
        ("anfang nicht spater als", "SNLT"),
        ("ende nicht fruher als", "FNET"),
        ("ende nicht spater als", "FNLT"),
        ("muss anfangen am", "MSO"),
        ("muss enden am", "MFO"),
        ("nicht vor", "SNET"),
        ("nicht nach", "FNLT"),
        ("no antes", "SNET"),
        ("no despues", "FNLT"),
        ("desde", "SNET"),
        ("hasta", "FNLT"),
        ("from", "SNET"),
        ("until", "FNLT"),
        ("ab", "SNET"),
        ("bis", "FNLT"),
    ];
    let (kind, rest) = match ALIAS.iter().find(|(a, _)| t.starts_with(a) && t[a.len()..].starts_with([' ', ':'])) {
        Some((a, k)) => {
            let r = t[a.len()..].trim_start_matches([' ', ':']).trim();
            let r = ["del ", "de ", "el ", "the ", "dem ", "den "].iter().find_map(|p| r.strip_prefix(p)).unwrap_or(r);
            (k.to_string(), r.trim().to_string())
        }
        None => {
            let split = t.find([' ', ':']).ok_or_else(|| msg!("edit.constraint_no_date", text = text))?;
            (t[..split].to_uppercase(), t[split + 1..].trim().to_string())
        }
    };
    if !CONSTRAINTS.contains(&kind.as_str()) || kind == "ASAP" || kind == "ALAP" {
        return Err(msg!("edit.unknown_constraint", text = text));
    }
    Ok(Some(json!({"type": kind, "date": date_text(&rest, lang)?})))
}

fn constraint_ops(it: &Value, id: &str, v: Option<Value>) -> Vec<Value> {
    let path = format!("/items/{}/constraint", esc(id));
    match v {
        Some(v) => vec![op("replace", &path, Some(v))],
        None if it.get("constraint").is_some() => vec![op("remove", &path, None)],
        None => vec![],
    }
}

fn leaf<'a>(doc: &'a Value, id: &str) -> Result<&'a Value, Msg> {
    let (_, it) = find(doc, id).ok_or_else(|| msg!("edit.not_found", id = id))?;
    if it["type"] == "summary" {
        return Err(msg!("edit.summary_dates"));
    }
    Ok(it)
}

/// Changes the constraint of a task or milestone (`constraint_text`).
pub fn set_constraint(doc: &Value, id: &str, text: &str, lang: Lang) -> Result<Vec<Value>, Msg> {
    let it = leaf(doc, id)?;
    Ok(constraint_ops(it, id, constraint_text(text, lang)?))
}

/// Writing a start, as in MS Project: not started, the task or milestone gets «Start No Earlier Than»
/// (SNET) on that date (no time = the first working minute of that day); started, its actual start changes.
/// `-` or empty removes the constraint (back to ASAP). The note warns if another constraint is replaced.
pub fn set_start(doc: &Value, id: &str, text: &str, lang: Lang) -> Result<(Vec<Value>, Option<Msg>), Msg> {
    let it = leaf(doc, id)?;
    if is_clear(text) {
        return Ok((constraint_ops(it, id, None), None));
    }
    let d = date_text(text, lang)?;
    let path = |f: &str| format!("/items/{}/{f}", esc(id));
    if it.get("actualStart").is_some() {
        let mut ops = vec![op("replace", &path("actualStart"), Some(json!(d)))];
        if let Some(f) = it["actualFinish"].as_str() {
            if it["type"] == "milestone" {
                ops.push(op("replace", &path("actualFinish"), Some(json!(d))));
            } else {
                check_order(&d, f, false)?;
            }
        }
        return Ok((ops, Some(msg!("edit.note_started_start"))));
    }
    let c = &it["constraint"];
    let note = match c["type"].as_str() {
        Some(t) if t != "ASAP" && t != "SNET" => Some(msg!(
            "edit.note_constraint_replaced",
            old = format!("{t}{}", c["date"].as_str().map(|x| format!(" {x}")).unwrap_or_default()),
            date = &d
        )),
        _ => None,
    };
    Ok((constraint_ops(it, id, Some(json!({"type": "SNET", "date": d}))), note))
}

/// Writing a finish, as in MS Project. Not started, the duration changes: the working time between its
/// scheduled start and that date (no time = at the end of that day's workday). Started, the remaining
/// duration changes: from where the engine resumes the pending work (`NodeResult::resume`, §7.7) to that date.
/// Finished, its actual finish changes. A milestone gets the same as when writing its start.
pub fn set_finish(doc: &Value, s: &Schedule, id: &str, text: &str, lang: Lang) -> Result<(Vec<Value>, Option<Msg>), Msg> {
    let it = leaf(doc, id)?;
    if is_clear(text) {
        return Err(msg!("edit.finish_needed", example = crate::i18n::t(lang, if lang.month_first() { "edit.date_example_us" } else { "edit.date_example" })));
    }
    if it["type"] == "milestone" {
        return set_start(doc, id, text, lang);
    }
    let d = date_text(text, lang)?;
    let path = |f: &str| format!("/items/{}/{f}", esc(id));
    if it.get("actualFinish").is_some() {
        check_order(it["actualStart"].as_str().unwrap_or(""), &d, false)?;
        return Ok((vec![op("replace", &path("actualFinish"), Some(json!(d)))], Some(msg!("edit.note_finished_finish"))));
    }
    let n = s.nodes.get(id).ok_or_else(|| msg!("edit.no_dates", id = id))?;
    let item = plan_item(s, id)?;
    let cal = &s.plan.calendars[&item.calendar];
    let mpd = cal.minutes_per_day.max(1);
    let f = finish_at(&d);
    match n.resume {
        Some(r) => {
            let m = cal.work_between(r, f);
            if m <= 0 {
                return Err(msg!("edit.finish_after_resume", date = format_instant(r).replace('T', " ")));
            }
            Ok((vec![op("replace", &path("remainingDuration"), Some(json!(minutes_iso(m, mpd))))], Some(msg!("edit.note_started_remaining"))))
        }
        None => {
            let m = cal.work_between(n.es, f);
            if m <= 0 {
                return Err(msg!("edit.finish_after_start", date = format_instant(n.es).replace('T', " ")));
            }
            Ok((vec![op("replace", &path("duration"), Some(json!(minutes_iso(m, mpd))))], None))
        }
    }
}

/// MS Project's "Update Project": what was planned before the status date is marked done on schedule.
pub fn update_through(doc: &Value, s: &Schedule, status: &str) -> Result<Vec<Value>, Msg> {
    let st = crate::calendar::parse_instant(status).ok_or_else(|| msg!("diag.bad_date", value = status))?.0;
    let mut ops = vec![op("replace", "/project/statusDate", Some(json!(status)))];
    for it in doc["items"].as_array().into_iter().flatten() {
        let id = it["id"].as_str().unwrap_or("");
        let Some(n) = s.nodes.get(id) else { continue };
        if it["type"] == "summary" || it.get("actualFinish").is_some() || n.es >= st {
            continue;
        }
        let path = |f: &str| format!("/items/{}/{f}", esc(id));
        if it.get("actualStart").is_none() {
            ops.push(op("replace", &path("actualStart"), Some(json!(format_instant(n.es)))));
        }
        if n.ef <= st {
            ops.push(op("replace", &path("actualFinish"), Some(json!(format_instant(n.ef)))));
            ops.push(op("replace", &path("percentComplete"), Some(json!(100))));
        } else {
            let cal = &s.plan.calendars[&s.plan.items.iter().find(|i| i.id == id).unwrap().calendar];
            let total = cal.work_between(n.es, n.ef).max(1);
            let done = cal.work_between(n.es, st);
            let pct = (done * 100 / total).clamp(0, 99);
            if it["percentComplete"].as_i64().unwrap_or(0) < pct {
                ops.push(op("replace", &path("percentComplete"), Some(json!(pct))));
                // What remains, in exact minutes: the rounded percentage must not move the finish.
                let left = total - done;
                ops.push(op("replace", &path("remainingDuration"), Some(json!(format!("PT{}H{}M", left / 60, left % 60)))));
            }
        }
    }
    Ok(ops)
}

/// Options for a trigger recipe.
#[derive(Default)]
pub struct Recipe<'a> {
    pub name: &'a str,
    pub task: Option<&'a str>,
    pub class: Option<&'a str>,
    pub days: Option<f64>,
    /// Recipient of email notices (by default, the «responsable» alias in the language).
    pub to: Option<&'a str>,
    /// (action, connector alias)
    pub actions: Vec<(&'a str, &'a str)>,
}

/// Recipes: stable id (in Spanish, the one stored in `recipe`), description key in the
/// catalog and English name, which the CLI also accepts (`recipe_id`).
pub const RECIPES: [(&str, &str, &str); 8] = [
    ("hito-se-mueve", "recipe.milestone_moves", "milestone-moves"),
    ("fin-se-atrasa", "recipe.finish_slips", "finish-slips"),
    ("tarea-terminada", "recipe.task_completed", "task-completed"),
    ("fecha-limite", "recipe.deadline_at_risk", "deadline-at-risk"),
    ("debia-empezar", "recipe.start_overdue", "start-overdue"),
    ("entra-en-ruta-critica", "recipe.becomes_critical", "becomes-critical"),
    ("revisar-plan", "recipe.review_plan", "review-plan"),
    ("resumen-semanal", "recipe.weekly_summary", "weekly-summary"),
];

/// Events of the review recipes, one per trigger: the project finish changes, a deadline becomes at
/// risk, and a new status date leaves behind a task's planned start (the weekly update).
/// The runtime groups activations from the same batch into a single review.
pub const REVIEW_EVENTS: [&str; 4] =
    ["hitos.project.finish_changed", "hitos.project.status_date_changed", "hitos.item.deadline_at_risk", "hitos.item.start_overdue"];

/// Id of a recipe from its Spanish or English name.
pub fn recipe_id(name: &str) -> Option<&'static str> {
    let n = name.trim().to_lowercase();
    RECIPES.iter().find(|r| r.0 == n || r.2 == n).map(|r| r.0)
}

/// Trigger from a recipe, without writing CEL by hand. `lang` is the language of the notice texts
/// stored in the trigger (subject, body, agent task).
pub fn recipe(doc: &Value, r: &Recipe, lang: Lang) -> Result<Value, Msg> {
    let n = r.days.unwrap_or(0.0);
    let class = r.class.map(|c| format!(" && item.class == '{}'", c.replace('\'', "")));
    let name = recipe_id(r.name).ok_or_else(|| {
        msg!("edit.unknown_recipe", name = r.name, options = RECIPES.iter().map(|x| if lang == Lang::Es { x.0 } else { x.2 }).collect::<Vec<_>>().join(", "))
    })?;
    let tx = |k: &str| crate::i18n::t(lang, k);
    let (event, cond, what) = match name {
        "hito-se-mueve" => ("hitos.item.finish_changed",
            format!("item.type == 'milestone'{} && (event.data.deltaDays > {n} || event.data.deltaDays < -{n})", class.unwrap_or_default()),
            tx("recipe.text.milestone_moves")),
        "fin-se-atrasa" => ("hitos.project.finish_changed", format!("event.data.deltaDays >= {n}"), tx("recipe.text.finish_slips")),
        "tarea-terminada" => ("hitos.item.completed", "true".to_string(), tx("recipe.text.task_completed")),
        "fecha-limite" => ("hitos.item.deadline_at_risk", format!("event.data.deltaDays > {n}"), tx("recipe.text.deadline_at_risk")),
        "debia-empezar" => ("hitos.item.start_overdue", "true".to_string(), tx("recipe.text.start_overdue")),
        "revisar-plan" | "resumen-semanal" => {
            return review_recipe(doc, r, name, lang);
        }
        _ => ("hitos.item.critical_changed", "event.data.critical".to_string(), tx("recipe.text.becomes_critical")),
    };
    if r.actions.is_empty() {
        return Err(msg!("edit.recipe_needs_action"));
    }
    let mut on = json!({"event": event});
    if let Some(t) = r.task {
        find(doc, t).ok_or_else(|| msg!("edit.not_found", id = t))?;
        on["target"] = json!(t);
    }
    let owner = tx("recipe.default_to");
    let body = crate::i18n::fill(&tx("recipe.body"), &|k| (k == "what").then(|| what.clone()));
    let agent_task = crate::i18n::fill(&tx("recipe.agent_task"), &|k| (k == "what").then(|| what.clone()));
    let mut approval = false;
    let actions: Vec<Value> = r
        .actions
        .iter()
        .map(|(a, alias)| {
            let input = match *a {
                "email.send" => json!({"to": r.to.unwrap_or(&owner), "subject": what, "body": body}),
                "webhook.call" => json!({"event": "{{event.type}}", "item": "{{item.id}}", "text": what}),
                "agent.run" => {
                    approval = true;
                    json!({"task": agent_task})
                }
                "command.run" => {
                    approval = true;
                    json!({"args": ["{{event.type}}", "{{item.id}}"]})
                }
                _ => json!({"text": what}),
            };
            json!({"action": a, "connector": alias, "input": input})
        })
        .collect();
    let mut t = json!({"id": next_id(doc, "TR-"), "on": on, "if": cond, "do": actions, "approval": {"required": approval}});
    t["recipe"] = json!(name);
    Ok(t)
}

/// Review recipes: a reviewer `agent.run` (`"role": "reviewer"`) and, if requested, actions that
/// send its report (`"include": "report"`, which the runtime fills with the agent's report).
/// `recipe` returns the project finish trigger; `recipe_all`, one per event in `REVIEW_EVENTS`.
fn review_recipe(doc: &Value, r: &Recipe, name: &str, lang: Lang) -> Result<Value, Msg> {
    if !r.actions.iter().any(|(a, _)| *a == "agent.run") {
        return Err(msg!("edit.recipe_needs_agent"));
    }
    if r.task.is_some() || r.class.is_some() {
        return Err(msg!("edit.recipe_whole_plan"));
    }
    let tx = |k: &str| crate::i18n::t(lang, k);
    let weekly = name == "resumen-semanal";
    let cond = match r.days {
        Some(n) if n > 0.0 => format!("event.data.deltaDays >= {n} || event.data.deltaDays <= -{n}"),
        _ => "true".to_string(),
    };
    let subject = tx(if weekly { "recipe.text.weekly_summary" } else { "recipe.text.review_plan" });
    let task = tx(if weekly { "recipe.agent_task_weekly" } else { "recipe.agent_task_review" });
    let owner = tx("recipe.default_to");
    // The agent goes first: the actions that send the report need it.
    let mut ordered: Vec<&(&str, &str)> = r.actions.iter().filter(|(a, _)| *a == "agent.run").collect();
    ordered.extend(r.actions.iter().filter(|(a, _)| *a != "agent.run"));
    let actions: Vec<Value> = ordered
        .into_iter()
        .map(|(a, alias)| {
            let input = match *a {
                "agent.run" => json!({"role": "reviewer", "task": task, "weekly": weekly}),
                "email.send" => json!({"to": r.to.unwrap_or(&owner), "subject": subject, "body": "", "include": "report"}),
                "webhook.call" => json!({"event": "{{event.type}}", "text": subject, "include": "report"}),
                "command.run" => json!({"args": ["{{event.type}}", "{{project.id}}"]}),
                _ => json!({"text": subject, "include": "report"}),
            };
            json!({"action": a, "connector": alias, "input": input})
        })
        .collect();
    // agent.run is high risk: always with approval.
    Ok(json!({"id": next_id(doc, "TR-"), "on": {"event": REVIEW_EVENTS[0]}, "if": cond, "do": actions, "approval": {"required": true}, "recipe": name}))
}

/// All triggers of a recipe. Review recipes give one per event in `REVIEW_EVENTS`, with
/// consecutive IDs; the others, just one, like `recipe`.
pub fn recipe_all(doc: &Value, r: &Recipe, lang: Lang) -> Result<Vec<Value>, Msg> {
    let first = recipe(doc, r, lang)?;
    if !matches!(first["recipe"].as_str(), Some("revisar-plan" | "resumen-semanal")) {
        return Ok(vec![first]);
    }
    let base: u64 = first["id"].as_str().and_then(|s| s.strip_prefix("TR-")).and_then(|n| n.parse().ok()).unwrap_or(1);
    let mut out = vec![first.clone()];
    for (k, ev) in REVIEW_EVENTS.iter().enumerate().skip(1) {
        let mut t = first.clone();
        t["id"] = json!(format!("TR-{}", base + k as u64));
        t["on"] = json!({"event": ev});
        // The days filter the project finish; an at-risk deadline or an overdue start always count.
        t["if"] = json!("true");
        out.push(t);
    }
    Ok(out)
}

// ---------- Calendars, absences and availability ----------

fn find_in<'a>(doc: &'a Value, coll: &str, id: &str) -> Option<&'a Value> {
    doc[coll].as_array()?.iter().find(|x| x["id"] == id)
}

fn cal_of<'a>(doc: &'a Value, id: &str) -> Result<&'a Value, Msg> {
    find_in(doc, "calendars", id).ok_or_else(|| msg!("edit.no_calendar", id = id))
}

fn is_date(s: &str) -> bool {
    s.len() == 10 && crate::calendar::parse_instant(s).is_some()
}

/// Weekdays typed by hand in Spanish, English or German: `lun-vie`, `lun,mié,vie`, `Mon-Fri`,
/// `Mo-Fr`, `1,2,3`, `sábado`, `Donnerstag` → 1 = Monday … 7 = Sunday. `do` is Sunday in Spanish and
/// Thursday (Donnerstag) in German: `lang` decides; full words are unambiguous.
pub fn weekdays_text(s: &str, lang: Lang) -> Result<Vec<i64>, Msg> {
    let one = |t: &str| -> Result<i64, Msg> {
        let t = sin_tildes(&t.trim().to_lowercase());
        let k = t.trim_end_matches('.');
        if let Ok(n) = k.parse::<i64>() {
            return (1..=7).contains(&n).then_some(n).ok_or_else(|| msg!("edit.bad_weekday_number", value = &t));
        }
        if k.starts_with("dom") {
            return Ok(7);
        }
        if k.starts_with("don") {
            return Ok(4);
        }
        let pre: String = k.chars().take(2).collect();
        Ok(match pre.as_str() {
            "lu" | "mo" => 1,
            "ma" | "tu" | "di" => 2,
            "mi" | "we" => 3,
            "ju" | "th" => 4,
            "vi" | "fr" => 5,
            "sa" => 6,
            "su" | "so" => 7,
            "do" if lang == Lang::De => 4,
            "do" => 7,
            _ => return Err(msg!("edit.bad_weekday", value = &t)),
        })
    };
    let mut out = vec![];
    for tok in s.split([',', ';', ' ']).map(str::trim).filter(|t| !t.is_empty()) {
        match tok.split_once('-') {
            Some((a, b)) => {
                let (a, b) = (one(a)?, one(b)?);
                if b < a {
                    return Err(msg!("edit.weekday_range_reversed", value = tok));
                }
                out.extend(a..=b);
            }
            None => out.push(one(tok)?),
        }
    }
    out.sort();
    out.dedup();
    if out.is_empty() {
        return Err(msg!("edit.no_weekday"));
    }
    Ok(out)
}

/// Hours typed by hand: `08:00-12:00, 13:00-17:00`, `8-12;13-17` → sorted `HH:MM-HH:MM` shifts.
/// Empty, `libre`, `off` or `frei` = non-working day.
pub fn shifts_text(s: &str) -> Result<Vec<String>, Msg> {
    let t = s.trim().to_lowercase();
    if t.is_empty() || ["libre", "-", "no", "off", "none", "frei", "nonworking"].contains(&t.as_str()) {
        return Ok(vec![]);
    }
    let hm = |x: &str| -> Option<i64> {
        let x = x.trim().replace('.', ":").replace('h', "");
        let (h, m) = x.split_once(':').unwrap_or((&x, "0"));
        let (h, m) = (h.trim().parse::<i64>().ok()?, m.trim().parse::<i64>().ok()?);
        (h * 60 + m <= 1440 && m < 60).then_some(h * 60 + m)
    };
    let mut v: Vec<(i64, i64)> = vec![];
    for tok in t.split([',', ';']).map(str::trim).filter(|x| !x.is_empty()) {
        let (a, b) = tok.split_once('-').ok_or_else(|| msg!("edit.bad_shift_format", value = tok))?;
        match (hm(a), hm(b)) {
            (Some(a), Some(b)) if a < b => v.push((a, b)),
            _ => return Err(msg!("diag.bad_shift", value = tok)),
        }
    }
    v.sort();
    if v.windows(2).any(|w| w[0].1 > w[1].0) {
        return Err(msg!("edit.shifts_overlap", value = s));
    }
    Ok(v.iter().map(|(a, b)| format!("{:02}:{:02}-{:02}:{:02}", a / 60, a % 60, b / 60, b % 60)).collect())
}

/// Holidays from an iCalendar file: each all-day VEVENT gives (start, last day if it is a range, name).
pub fn ics_days(text: &str) -> Vec<(String, Option<String>, String)> {
    let mut out = vec![];
    let unfolded = text.replace("\r\n ", "").replace("\n ", "");
    for ev in unfolded.split("BEGIN:VEVENT").skip(1) {
        let field = |k: &str| ev.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_once(':')).map(|x| x.1.trim().to_string());
        let date = |s: String| (s.len() >= 8).then(|| format!("{}-{}-{}", &s[..4], &s[4..6], &s[6..8]));
        let Some(start) = field("DTSTART").and_then(date) else { continue };
        // An all-day DTEND is exclusive: the last holiday is the day before.
        let end = field("DTEND").and_then(date).and_then(|e| {
            let t = crate::calendar::parse_instant(&e)?.0 - 1440;
            let last = format_instant(t)[..10].to_string();
            (last > start).then_some(last)
        });
        out.push((start, end, field("SUMMARY").unwrap_or_default().replace("\\,", ",")));
    }
    out
}

/// Key of an exception: two exceptions with the same key are the same one (the new one replaces).
fn exception_key(e: &Value) -> (String, String, String) {
    let s = |k: &str| e[k].as_str().unwrap_or("").to_string();
    (s("every"), s("date"), format!("{}/{}", s("from"), s("to")))
}

fn push_exceptions(cal: &Value, new: Vec<Value>) -> Vec<Value> {
    let mut list = cal["exceptions"].as_array().cloned().unwrap_or_default();
    for e in new {
        match list.iter().position(|x| exception_key(x) == exception_key(&e)) {
            Some(i) => list[i] = e,
            None => list.push(e),
        }
    }
    list
}

/// An exception from its parts: one day, a range (`to`) or every year (`yearly`, with `date` YYYY-MM-DD or MM-DD).
/// `shifts` are the hours that ARE worked that day (empty = non-working).
pub fn exception_value(date: &str, to: Option<&str>, yearly: bool, shifts: &[String], name: Option<&str>) -> Result<Value, Msg> {
    let mut e = if yearly {
        let md = if date.len() == 10 { &date[5..] } else { date };
        if !is_date(&format!("2000-{md}")) {
            return Err(msg!("edit.bad_yearly_date", value = date));
        }
        json!({"every": "year", "date": md})
    } else {
        if !is_date(date) {
            return Err(msg!("edit.bad_iso_date", value = date));
        }
        match to.filter(|t| *t != date) {
            Some(t) if !is_date(t) => return Err(msg!("diag.bad_date", value = t)),
            Some(t) if t < date => return Err(msg!("edit.range_reversed", from = date, to = t)),
            Some(t) => json!({"from": date, "to": t}),
            None => json!({"date": date}),
        }
    };
    if let Some(n) = name.filter(|n| !n.trim().is_empty()) {
        e["name"] = json!(n.trim());
    }
    if !shifts.is_empty() {
        e["shifts"] = json!(shifts);
    }
    Ok(e)
}

/// Adds (or replaces, if it is the same day or range) an exception in a calendar.
pub fn add_exception(doc: &Value, calendar: &str, e: Value) -> Result<Vec<Value>, Msg> {
    let cal = cal_of(doc, calendar)?;
    Ok(vec![op("replace", &format!("/calendars/{}/exceptions", esc(calendar)), Some(json!(push_exceptions(cal, vec![e]))))])
}

/// Holidays from an .ics as exceptions of a calendar. Days already present are replaced, not duplicated.
pub fn import_ics(doc: &Value, calendar: &str, text: &str) -> Result<Vec<Value>, Msg> {
    let cal = cal_of(doc, calendar)?;
    let days = ics_days(text);
    if days.is_empty() {
        return Err(msg!("edit.ics_empty"));
    }
    let new = days.iter().map(|(a, b, n)| exception_value(a, b.as_deref(), false, &[], Some(n))).collect::<Result<Vec<_>, _>>()?;
    Ok(vec![op("replace", &format!("/calendars/{}/exceptions", esc(calendar)), Some(json!(push_exceptions(cal, new))))])
}

/// Removes exceptions and old holidays (`holidays`) by date (one falling within a range also counts) or by name.
pub fn remove_exception(doc: &Value, calendar: &str, date: Option<&str>, name: Option<&str>) -> Result<Vec<Value>, Msg> {
    let cal = cal_of(doc, calendar)?;
    if date.is_none() && name.is_none() {
        return Err(msg!("edit.exception_needs_key"));
    }
    let hit = |e: &Value| {
        let s = |k: &str| e[k].as_str().unwrap_or("");
        let by_date = date.is_some_and(|d| {
            if e["every"] == "year" {
                d.get(5..).unwrap_or(d) == s("date") || d == s("date")
            } else {
                s("date") == d || (!s("from").is_empty() && s("from") <= d && d <= s("to"))
            }
        });
        by_date || name.is_some_and(|n| s("name").eq_ignore_ascii_case(n.trim()))
    };
    let all = cal["exceptions"].as_array().cloned().unwrap_or_default();
    let keep: Vec<Value> = all.iter().filter(|e| !hit(e)).cloned().collect();
    let hol = cal["holidays"].as_array().cloned().unwrap_or_default();
    let keep_h: Vec<Value> = hol.iter().filter(|h| date.is_none_or(|d| h.as_str() != Some(d))).cloned().collect();
    if keep.len() == all.len() && keep_h.len() == hol.len() {
        return Err(msg!("edit.no_such_exception", calendar = calendar));
    }
    let path = |f: &str| format!("/calendars/{}/{f}", esc(calendar));
    let mut ops = vec![];
    if keep.len() != all.len() {
        ops.push(if keep.is_empty() { op("remove", &path("exceptions"), None) } else { op("replace", &path("exceptions"), Some(json!(keep))) });
    }
    if keep_h.len() != hol.len() {
        ops.push(if keep_h.is_empty() { op("remove", &path("holidays"), None) } else { op("replace", &path("holidays"), Some(json!(keep_h))) });
    }
    Ok(ops)
}

/// Own hours for a weekday (1 = Monday): `Some([])` = non-working, `None` = back to the general hours.
pub fn calendar_week(doc: &Value, calendar: &str, day: i64, shifts: Option<Vec<String>>) -> Result<Vec<Value>, Msg> {
    let cal = cal_of(doc, calendar)?;
    if !(1..=7).contains(&day) {
        return Err(msg!("edit.bad_weekday_number", value = day));
    }
    let path = format!("/calendars/{}/week/{day}", esc(calendar));
    Ok(match shifts {
        Some(s) => vec![op("replace", &path, Some(json!(s)))],
        None if cal["week"].get(day.to_string()).is_some() => vec![op("remove", &path, None)],
        None => vec![],
    })
}

/// `Obra Norte` → `obra-norte`.
pub fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.trim().to_lowercase().chars() {
        let c = match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c if c.is_ascii_alphanumeric() => c,
            _ => '-',
        };
        if c != '-' || !out.ends_with('-') {
            out.push(c);
        }
    }
    out.trim_matches('-').to_string()
}

fn unique_id(doc: &Value, coll: &str, want: &str) -> String {
    let want = if want.is_empty() { "cal" } else { want };
    let taken = |x: &str| find_in(doc, coll, x).is_some() || (coll == "calendars" && x == "standard");
    if !taken(want) {
        return want.to_string();
    }
    (2..).map(|n| format!("{want}-{n}")).find(|x| !taken(x)).unwrap()
}

/// New calendar: from a predefined one (`preset`), inheriting from another (`base`) or, with neither,
/// inheriting from the project calendar. Returns the id (by default, the one from the name) and the operations.
pub fn new_calendar(doc: &Value, id: Option<&str>, name: &str, base: Option<&str>, preset: Option<&str>) -> Result<(String, Vec<Value>), Msg> {
    let id = match id.map(str::trim).filter(|x| !x.is_empty()) {
        Some(x) if find_in(doc, "calendars", x).is_some() || x == "standard" => return Err(msg!("edit.calendar_exists", id = x)),
        Some(x) => x.to_string(),
        None => unique_id(doc, "calendars", &slug(if name.trim().is_empty() { preset.unwrap_or("calendario") } else { name })),
    };
    let name = if name.trim().is_empty() { id.as_str() } else { name.trim() };
    let mut c = match preset {
        Some(p) => calendar_preset(p).ok_or_else(|| msg!("edit.unknown_calendar_preset", name = p, options = PRESETS.join(", ")))?,
        None => json!({}),
    };
    let base = match (base, preset) {
        (Some(b), _) => {
            cal_of(doc, b)?;
            Some(b.to_string())
        }
        (None, None) => doc["project"]["calendar"].as_str().filter(|p| find_in(doc, "calendars", p).is_some()).map(String::from),
        (None, Some(_)) => None,
    };
    if base.is_none() && preset.is_none() {
        c = calendar_preset("lun-vie-8-17").unwrap();
    }
    c["id"] = json!(id);
    c["name"] = json!(name);
    if let Some(b) = base {
        c["base"] = json!(b);
    }
    Ok((id.clone(), vec![op("add", "/calendars/-", Some(c))]))
}

/// Who uses a calendar: project, items, resources and calendars that inherit from it.
pub fn calendar_users(doc: &Value, calendar: &str) -> Vec<Msg> {
    calendar_user_refs(doc, calendar)
        .into_iter()
        .map(|(kind, id)| match kind {
            "project" => msg!("edit.user_project"),
            "items" => msg!("edit.user_item", id = id),
            "resources" => msg!("edit.user_resource", id = id),
            _ => msg!("edit.user_calendar", id = id),
        })
        .collect()
}

/// Same as `calendar_users`, as (collection, id): `("project", "")`, `("items", "T1")`…
fn calendar_user_refs(doc: &Value, calendar: &str) -> Vec<(&'static str, String)> {
    let mut out = vec![];
    if doc["project"]["calendar"] == calendar {
        out.push(("project", String::new()));
    }
    for coll in ["items", "resources"] {
        for x in doc[coll].as_array().into_iter().flatten().filter(|x| x["calendar"] == calendar) {
            out.push((coll, x["id"].as_str().unwrap_or("").to_string()));
        }
    }
    for c in doc["calendars"].as_array().into_iter().flatten().filter(|c| c["base"] == calendar) {
        out.push(("calendars", c["id"].as_str().unwrap_or("").to_string()));
    }
    out
}

/// Absence of a person (vacation, sick leave, a day off): an exception in THEIR calendar.
/// If they have no own calendar (none, or a shared one), `res-<id>` is created inheriting from the one
/// they used (or the project's) and assigned to them. `shifts`: hours they do work that day (empty = all day).
/// `lang` is the language of the default name («Ausencia»).
#[allow(clippy::too_many_arguments)]
pub fn absence(doc: &Value, resource: &str, from: &str, to: Option<&str>, shifts: &[String], name: Option<&str>, lang: Lang) -> Result<Vec<Value>, Msg> {
    let r = find_in(doc, "resources", resource).ok_or_else(|| msg!("edit.no_resource", id = resource))?;
    let default_name = crate::i18n::t(lang, "edit.absence");
    let e = exception_value(from, to, false, shifts, Some(name.unwrap_or(&default_name)))?;
    let current = r["calendar"].as_str().filter(|c| find_in(doc, "calendars", c).is_some());
    // Own = used only by this resource.
    if let Some(c) = current.filter(|c| calendar_user_refs(doc, c) == [("resources", resource.to_string())]) {
        return add_exception(doc, c, e);
    }
    let id = unique_id(doc, "calendars", &format!("res-{}", slug(resource)));
    let mut cal = json!({"id": id, "name": r["name"].as_str().unwrap_or(resource), "exceptions": [e]});
    match current.or(doc["project"]["calendar"].as_str().filter(|p| find_in(doc, "calendars", p).is_some())) {
        Some(b) => cal["base"] = json!(b),
        // No calendar in the plan: the engine's standard one, written explicitly.
        None => {
            let p = calendar_preset("lun-vie-8-17").unwrap();
            cal["workdays"] = p["workdays"].clone();
            cal["shifts"] = p["shifts"].clone();
        }
    }
    Ok(vec![op("add", "/calendars/-", Some(cal)), op("replace", &format!("/resources/{}/calendar", esc(resource)), Some(json!(id)))])
}

/// Capacity typed by hand: `50%`, `0,5`, `2` → format value (text with % or number).
pub fn units_value(s: &str) -> Result<Value, Msg> {
    let t = s.trim().replace(',', ".").replace(' ', "");
    let bad = || msg!("edit.bad_units", value = s);
    match t.strip_suffix('%') {
        Some(p) => {
            let n: f64 = p.parse().map_err(|_| bad())?;
            (n.is_finite() && n >= 0.0).then(|| json!(t)).ok_or_else(bad)
        }
        None => {
            let n: f64 = t.parse().map_err(|_| bad())?;
            let v = if n.fract() == 0.0 { json!(n as i64) } else { json!(n) };
            (n.is_finite() && n >= 0.0).then_some(v).ok_or_else(bad)
        }
    }
}

/// Replaces a resource's availability periods (empty list = removes it).
pub fn set_availability(doc: &Value, resource: &str, periods: &[Value]) -> Result<Vec<Value>, Msg> {
    let r = find_in(doc, "resources", resource).ok_or_else(|| msg!("edit.no_resource", id = resource))?;
    let mut clean = vec![];
    for p in periods {
        let mut v = json!({});
        for k in ["from", "to"] {
            match p.get(k) {
                None | Some(Value::Null) => {}
                Some(Value::String(d)) if d.is_empty() => {}
                Some(Value::String(d)) if is_date(d) => v[k] = json!(d),
                Some(x) => return Err(msg!("edit.bad_availability_date", value = x)),
            }
        }
        if let (Some(a), Some(b)) = (v["from"].as_str(), v["to"].as_str()) {
            if b < a {
                return Err(msg!("edit.period_reversed", from = a, to = b));
            }
        }
        v["units"] = match &p["units"] {
            Value::String(s) => units_value(s)?,
            Value::Number(n) if n.as_f64().is_some_and(|x| x >= 0.0) => json!(n),
            x => return Err(msg!("edit.bad_availability_units", value = x)),
        };
        clean.push(v);
    }
    let path = format!("/resources/{}/availability", esc(resource));
    Ok(match (clean.is_empty(), r.get("availability").is_some()) {
        (true, true) => vec![op("remove", &path, None)],
        (true, false) => vec![],
        (false, _) => vec![op("replace", &path, Some(json!(clean)))],
    })
}

/// Adds an availability period at the end (the last one covering a day is the one that applies).
pub fn add_availability(doc: &Value, resource: &str, from: Option<&str>, to: Option<&str>, units: &str) -> Result<Vec<Value>, Msg> {
    let r = find_in(doc, "resources", resource).ok_or_else(|| msg!("edit.no_resource", id = resource))?;
    let mut list = r["availability"].as_array().cloned().unwrap_or_default();
    let mut p = json!({"units": units});
    if let Some(f) = from {
        p["from"] = json!(f);
    }
    if let Some(t) = to {
        p["to"] = json!(t);
    }
    list.push(p);
    set_availability(doc, resource, &list)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cal_plan() -> Value {
        json!({"hitos": "0.1", "project": {"start": "2027-03-01", "calendar": "lun-vie-8-17"},
            "calendars": [calendar_preset("lun-vie-8-17").unwrap()],
            "resources": [{"id": "ana", "name": "Ana"}, {"id": "luis", "name": "Luis", "calendar": "lun-vie-8-17"}],
            "items": [{"id": "T1", "type": "task", "name": "A", "duration": "P5D"}],
            "assignments": [{"task": "T1", "resource": "ana"}]})
    }

    fn fin(d: &Value) -> String {
        crate::schedule_document(d, crate::Options::default()).unwrap().0["computed"]["items"]["T1"]["finish"].as_str().unwrap().to_string()
    }

    #[test]
    fn dias_y_horarios_escritos_a_mano() {
        let es = Lang::Es;
        assert_eq!(weekdays_text("lun-vie", es).unwrap(), [1, 2, 3, 4, 5]);
        assert_eq!(weekdays_text("lun,mié,vie", es).unwrap(), [1, 3, 5]);
        assert_eq!(weekdays_text("1,2,3", es).unwrap(), [1, 2, 3]);
        assert_eq!(weekdays_text("sábado", es).unwrap(), [6]);
        assert_eq!(weekdays_text("martes", es).unwrap(), [2]);
        assert_eq!(weekdays_text("do", es).unwrap(), [7]);
        assert!(weekdays_text("xx", es).is_err());
        // English and German; «Do» is Thursday in German, Sunday in Spanish.
        assert_eq!(weekdays_text("Mon-Fri", Lang::En).unwrap(), [1, 2, 3, 4, 5]);
        assert_eq!(weekdays_text("Mo-Fr", Lang::De).unwrap(), [1, 2, 3, 4, 5]);
        assert_eq!(weekdays_text("Di,Do", Lang::De).unwrap(), [2, 4]);
        assert_eq!(weekdays_text("Donnerstag, Sonntag", Lang::Es).unwrap(), [4, 7]);
        assert_eq!(weekdays_text("domingo", Lang::De).unwrap(), [7]);
        assert_eq!(weekdays_text("Sat,Sun", Lang::En).unwrap(), [6, 7]);
        assert!(shifts_text("frei").unwrap().is_empty());
        assert!(shifts_text("off").unwrap().is_empty());
        assert_eq!(shifts_text("8-12, 13:00-17:00").unwrap(), ["08:00-12:00", "13:00-17:00"]);
        assert_eq!(shifts_text("13-17;8-12").unwrap(), ["08:00-12:00", "13:00-17:00"]);
        assert!(shifts_text("libre").unwrap().is_empty());
        assert!(shifts_text("8-12,11-14").is_err());
        assert!(shifts_text("12-8").is_err());
    }

    #[test]
    fn sucesoras_escritas_a_mano() {
        // X (row 1) and phase F (row 2) with A inside; C is standalone (row 4).
        let doc = json!({"hitos": "0.1", "project": {"start": "2027-03-01"},
            "items": [{"id": "X", "type": "task", "duration": "P2D"}, {"id": "F", "type": "summary"},
                      {"id": "A", "type": "task", "duration": "P1D", "parent": "F"}, {"id": "C", "type": "task", "duration": "P1D"}],
            "links": [{"from": "X", "to": "C"}]});
        // Replaces X's successors: the existing one (C) is removed; the phase comes in with SS and a lag.
        let ops = set_successors(&doc, "X", "2SS+1d").unwrap();
        let d = crate::ops::apply(&doc, &ops).unwrap();
        assert_eq!(d["links"], json!([{"from": "X", "to": "F", "type": "SS", "lag": "P1D"}]));
        // What the phase contains waits for X (§7.5): A starts one day after X.
        let c = crate::schedule_document(&d, crate::Options::default()).unwrap().0;
        assert_eq!(c["computed"]["items"]["A"]["start"], json!("2027-03-02T08:00"));
        // Empty removes all successors; a row that does not exist is an error.
        assert_eq!(crate::ops::apply(&d, &set_successors(&d, "X", "").unwrap()).unwrap()["links"], json!([]));
        assert!(set_successors(&doc, "X", "9").is_err());
    }

    #[test]
    fn festivos_desde_ics() {
        let ics = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20271225\r\nDTEND;VALUE=DATE:20271226\r\nSUMMARY:Navidad\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20270802\r\nDTEND;VALUE=DATE:20270807\r\nSUMMARY:Cierre de verano\r\nEND:VEVENT\r\nEND:VCALENDAR";
        let d = ics_days(ics);
        assert_eq!(d[0], ("2027-12-25".into(), None, "Navidad".into()));
        assert_eq!(d[1], ("2027-08-02".into(), Some("2027-08-06".into()), "Cierre de verano".into()));
        let doc = cal_plan();
        let ops = import_ics(&doc, "lun-vie-8-17", ics).unwrap();
        let d = crate::ops::apply(&doc, &ops).unwrap();
        assert_eq!(d["calendars"][0]["exceptions"], json!([{"date": "2027-12-25", "name": "Navidad"}, {"from": "2027-08-02", "to": "2027-08-06", "name": "Cierre de verano"}]));
        // Importing twice does not duplicate.
        let d2 = crate::ops::apply(&d, &import_ics(&d, "lun-vie-8-17", ics).unwrap()).unwrap();
        assert_eq!(d2["calendars"][0]["exceptions"].as_array().unwrap().len(), 2);
        assert!(import_ics(&doc, "nada", ics).is_err());
    }

    #[test]
    fn excepciones_se_anaden_reemplazan_y_quitan() {
        let doc = cal_plan();
        // Monday 1 to Friday 5 March; with a holiday on Wednesday 3, T1 finishes Monday 8.
        let e = exception_value("2027-03-03", None, false, &[], Some("San Emeterio")).unwrap();
        let d = crate::ops::apply(&doc, &add_exception(&doc, "lun-vie-8-17", e).unwrap()).unwrap();
        assert_eq!(fin(&d), "2027-03-08T17:00");
        // The same date with a half day replaces the previous one.
        let e = exception_value("2027-03-03", None, false, &["08:00-12:00".into()], None).unwrap();
        let d = crate::ops::apply(&d, &add_exception(&d, "lun-vie-8-17", e).unwrap()).unwrap();
        assert_eq!(d["calendars"][0]["exceptions"].as_array().unwrap().len(), 1);
        assert_eq!(fin(&d), "2027-03-08T12:00");
        let d = crate::ops::apply(&d, &remove_exception(&d, "lun-vie-8-17", Some("2027-03-03"), None).unwrap()).unwrap();
        assert!(d["calendars"][0].get("exceptions").is_none());
        assert_eq!(fin(&d), "2027-03-05T17:00");
        assert!(remove_exception(&d, "lun-vie-8-17", Some("2027-03-03"), None).is_err());
        assert_eq!(exception_value("2027-12-24", None, true, &[], None).unwrap(), json!({"every": "year", "date": "12-24"}));
        assert!(exception_value("2027-03-09", Some("2027-03-01"), false, &[], None).is_err());
    }

    #[test]
    fn horario_de_un_dia_de_la_semana() {
        let doc = cal_plan();
        // Friday off: T1 (5 d from Monday 1) finishes Monday 8.
        let d = crate::ops::apply(&doc, &calendar_week(&doc, "lun-vie-8-17", 5, Some(vec![])).unwrap()).unwrap();
        assert_eq!(d["calendars"][0]["week"], json!({"5": []}));
        assert_eq!(fin(&d), "2027-03-08T17:00");
        let d = crate::ops::apply(&d, &calendar_week(&d, "lun-vie-8-17", 5, None).unwrap()).unwrap();
        assert_eq!(fin(&d), "2027-03-05T17:00");
        assert!(calendar_week(&doc, "lun-vie-8-17", 8, None).is_err());
    }

    #[test]
    fn calendario_nuevo_con_id_unico() {
        let doc = cal_plan();
        let (id, ops) = new_calendar(&doc, None, "Turno de Tarde", None, Some("lun-vie-7-16")).unwrap();
        assert_eq!(id, "turno-de-tarde");
        assert_eq!(ops[0]["value"]["workdays"], json!([1, 2, 3, 4, 5]));
        let (id, ops) = new_calendar(&doc, None, "lun-vie-8-17", None, None).unwrap();
        assert_eq!(id, "lun-vie-8-17-2");
        // With neither preset nor base, inherits from the project calendar.
        assert_eq!(ops[0]["value"]["base"], "lun-vie-8-17");
        assert!(new_calendar(&doc, Some("lun-vie-8-17"), "X", None, None).is_err());
        assert!(new_calendar(&doc, None, "X", Some("nada"), None).is_err());
        crate::ops::apply(&doc, &ops).unwrap();
    }

    #[test]
    fn ausencia_crea_el_calendario_personal() {
        let doc = cal_plan();
        let ops = absence(&doc, "ana", "2027-03-03", Some("2027-03-04"), &[], Some("Vacaciones"), Lang::Es).unwrap();
        let d = crate::ops::apply(&doc, &ops).unwrap();
        assert_eq!(d["resources"][0]["calendar"], "res-ana");
        let c = &d["calendars"][1];
        assert_eq!(c["base"], "lun-vie-8-17");
        assert_eq!(c["exceptions"], json!([{"from": "2027-03-03", "to": "2027-03-04", "name": "Vacaciones"}]));
        // The task uses the resource's calendar: two more days.
        assert_eq!(fin(&d), "2027-03-09T17:00");
        // A second absence goes to the same personal calendar.
        let ops = absence(&d, "ana", "2027-03-10", None, &[], None, Lang::Es).unwrap();
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0]["path"], "/calendars/res-ana/exceptions");
        // Luis uses the project calendar (shared): an own one is created for him, inheriting from it.
        let ops = absence(&doc, "luis", "2027-03-03", None, &[], None, Lang::De).unwrap();
        assert_eq!(ops[0]["value"]["base"], "lun-vie-8-17");
        assert_eq!(ops[0]["value"]["exceptions"][0]["name"], "Abwesenheit");
        assert!(absence(&doc, "nadie", "2027-03-03", None, &[], None, Lang::Es).is_err());
    }

    #[test]
    fn disponibilidad_por_periodos() {
        let doc = cal_plan();
        let ops = add_availability(&doc, "ana", Some("2027-03-15"), Some("2027-04-30"), "50%").unwrap();
        assert_eq!(ops[0]["value"], json!([{"from": "2027-03-15", "to": "2027-04-30", "units": "50%"}]));
        let d = crate::ops::apply(&doc, &ops).unwrap();
        let ops = add_availability(&d, "ana", None, Some("2027-03-14"), "0").unwrap();
        assert_eq!(ops[0]["value"][1], json!({"to": "2027-03-14", "units": 0}));
        assert_eq!(set_availability(&d, "ana", &[]).unwrap()[0]["op"], "remove");
        assert!(add_availability(&doc, "ana", Some("2027-04-01"), Some("2027-03-01"), "1").is_err());
        assert!(add_availability(&doc, "ana", None, None, "mucho").is_err());
    }

    #[test]
    fn duraciones_escritas_a_mano() {
        assert_eq!(duration_text("3d").unwrap(), "P3D");
        assert_eq!(duration_text("3 días").unwrap(), "P3D");
        assert_eq!(duration_text("2sem").unwrap(), "P10D");
        assert_eq!(duration_text("4h").unwrap(), "PT4H");
        assert_eq!(duration_text("90m").unwrap(), "PT1H30M");
        assert_eq!(duration_text("0,5d").unwrap(), "PT4H");
        assert_eq!(duration_text("-1d").unwrap(), "-P1D");
        assert_eq!(duration_text("P5D").unwrap(), "P5D");
        // English and German.
        assert_eq!(duration_text("3 days").unwrap(), "P3D");
        assert_eq!(duration_text("3 Tage").unwrap(), "P3D");
        assert_eq!(duration_text("3T").unwrap(), "P3D");
        assert_eq!(duration_text("2 Wochen").unwrap(), "P10D");
        assert_eq!(duration_text("2w").unwrap(), "P10D");
        assert_eq!(duration_text("4 Std.").unwrap(), "PT4H");
        assert_eq!(duration_text("4 hours").unwrap(), "PT4H");
        assert_eq!(duration_text("30 Minuten").unwrap(), "PT30M");
        assert!(duration_text("3 Monde").is_err());
    }

    #[test]
    fn predecesoras_como_ms_project() {
        let doc = json!({"items": [{"id": "T1"}, {"id": "T2"}, {"id": "A7"}]});
        let p = parse_predecessors(&doc, "T1FS+2d; 2SS; A7FF-1d, T1+50%").unwrap();
        assert_eq!(p[0], Pred { id: "T1".into(), kind: "FS".into(), lag: Some("P2D".into()) });
        assert_eq!(p[1], Pred { id: "T2".into(), kind: "SS".into(), lag: None });
        assert_eq!(p[2], Pred { id: "A7".into(), kind: "FF".into(), lag: Some("-P1D".into()) });
        assert_eq!(p[3].lag.as_deref(), Some("50%"));
        assert!(parse_predecessors(&doc, "X9").is_err());
        assert!(parse_predecessors(&doc, "4").is_err());
    }

    #[test]
    fn los_numeros_son_filas_del_esquema() {
        // In the file, X comes before F's children; on screen (outline order), after.
        let doc = json!({"items": [{"id": "F", "type": "summary"}, {"id": "X"}, {"id": "A", "parent": "F"},
            {"id": "G", "type": "summary", "parent": "F"}, {"id": "B", "parent": "G"}, {"id": "C"}]});
        assert_eq!(crate::model::outline_order(&doc), ["F", "A", "G", "B", "X", "C"]);
        let p = parse_predecessors(&doc, "5; 2FS+1d; B").unwrap();
        assert_eq!([p[0].id.as_str(), p[1].id.as_str(), p[2].id.as_str()], ["X", "A", "B"]);
        assert_eq!(set_link(&doc, "5", "C", None, None).unwrap()[0]["path"], "/links/X/C");
        assert_eq!(item_ref(&doc, "7").unwrap_err().render(Lang::Es), "No hay fila 7");
        assert_eq!(item_ref(&doc, "7").unwrap_err().render(Lang::En), "There is no row 7");
        assert_eq!(item_ref(&doc, "7").unwrap_err().render(Lang::De), "Es gibt keine Zeile 7");
    }

    #[test]
    fn actualizar_al_dia_no_mueve_el_plan() {
        let doc = json!({"hitos": "0.1", "project": {"start": "2027-01-04"},
            "items": [{"id": "A", "type": "task", "duration": "P3D"}, {"id": "B", "type": "task", "duration": "P2D"}],
            "links": [{"from": "A", "to": "B", "type": "FS"}]});
        let fin = |d: &Value| crate::schedule_document(d, crate::Options::default()).unwrap().0["computed"]["finish"].clone();
        let (plan, _) = crate::parse_plan(&doc);
        let s = crate::schedule(plan.unwrap(), crate::Options::default()).unwrap();
        // Status on Wed 6 at 00:00: A has done 2 of 3 days (66 %); B has not started.
        let d = crate::ops::apply(&doc, &update_through(&doc, &s, "2027-01-06").unwrap()).unwrap();
        assert_eq!(d["items"][0]["percentComplete"], 66);
        assert!(d["items"][1].get("actualStart").is_none());
        assert_eq!(fin(&d), fin(&doc));
    }

    #[test]
    fn sangrar_convierte_la_anterior_en_resumen() {
        let doc = json!({"hitos": "0.1", "project": {"start": "2027-01-04"},
            "items": [{"id": "A", "type": "task", "duration": "P1D"}, {"id": "B", "type": "task", "duration": "P1D"}], "links": []});
        let d = crate::ops::apply(&doc, &indent(&doc, "B").unwrap()).unwrap();
        assert_eq!(d["items"][0]["type"], "summary");
        assert_eq!(d["items"][1]["parent"], "A");
        let d2 = crate::ops::apply(&d, &outdent(&d, "B").unwrap()).unwrap();
        assert!(d2["items"][1].get("parent").is_none());
        assert_eq!(d2["items"][0]["type"], "task");
    }

    // Standard calendar: Monday to Friday, 08:00-12:00 and 13:00-17:00. The plan starts Monday 4 January 2027.
    // A: 4 d, started Monday 4, at 50 % (2 d done: Mon 4 and Tue 5). Status date: Wednesday 6 at 00:00.
    // B: 3 d, FS after A.
    fn avance_plan() -> Value {
        json!({"hitos": "0.1", "project": {"start": "2027-01-04", "statusDate": "2027-01-06"},
            "items": [{"id": "A", "type": "task", "duration": "P4D", "actualStart": "2027-01-04", "percentComplete": 50},
                      {"id": "B", "type": "task", "duration": "P3D"},
                      {"id": "M", "type": "milestone"},
                      {"id": "F", "type": "summary"}],
            "links": [{"from": "A", "to": "B", "type": "FS"}]})
    }

    fn sch(d: &Value) -> Schedule {
        crate::schedule(crate::parse_plan(d).0.unwrap(), crate::Options::default()).unwrap()
    }

    fn calc(d: &Value, ops: &[Value]) -> Value {
        let d = crate::ops::apply(d, ops).unwrap();
        crate::schedule_document(&d, crate::Options::default()).unwrap().0
    }

    fn dates(d: &Value, id: &str) -> (String, String) {
        let c = &d["computed"]["items"][id];
        (c["start"].as_str().unwrap().into(), c["finish"].as_str().unwrap().into())
    }

    #[test]
    fn fechas_escritas_a_mano() {
        let date_text = |s: &str| super::date_text(s, Lang::Es);
        assert_eq!(date_text("10/03/2027").unwrap(), "2027-03-10");
        assert_eq!(date_text("10/03/27").unwrap(), "2027-03-10");
        assert_eq!(date_text("1/3/27").unwrap(), "2027-03-01");
        assert_eq!(date_text("10-03-2027").unwrap(), "2027-03-10");
        assert_eq!(date_text("2027-03-10").unwrap(), "2027-03-10");
        assert_eq!(date_text("2027-03-10 14:00").unwrap(), "2027-03-10T14:00");
        assert_eq!(date_text("2027-03-10T14:00").unwrap(), "2027-03-10T14:00");
        assert_eq!(date_text("10/03/2027 8:30").unwrap(), "2027-03-10T08:30");
        assert_eq!(date_text("mié 10/03/27 14:00").unwrap(), "2027-03-10T14:00");
        assert_eq!(date_text("10 mar 2027").unwrap(), "2027-03-10");
        assert_eq!(date_text("10 de marzo de 2027").unwrap(), "2027-03-10");
        assert_eq!(date_text("5 Dic 2027").unwrap(), "2027-12-05");
        for bad in ["31/02/2027", "10/13/2027", "mañana", "10/03", "10/03/2027 25:00", ""] {
            assert!(date_text(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn fechas_en_ingles_y_aleman() {
        let en = |s: &str| super::date_text(s, Lang::En);
        let us = |s: &str| super::date_text(s, Lang::EnUs);
        let de = |s: &str| super::date_text(s, Lang::De);
        // English outside the US: day first; en-US: month first. ISO always.
        assert_eq!(en("10/03/2027").unwrap(), "2027-03-10");
        assert_eq!(us("03/10/2027").unwrap(), "2027-03-10");
        assert_eq!(us("3/10/27 2:30").unwrap(), "2027-03-10T02:30");
        assert_eq!(us("2027-03-10").unwrap(), "2027-03-10");
        assert!(us("13/03/2027").is_err());
        assert_eq!(en("March 10, 2027").unwrap(), "2027-03-10");
        assert_eq!(us("Mar 10 2027").unwrap(), "2027-03-10");
        assert_eq!(en("10 March 2027").unwrap(), "2027-03-10");
        assert_eq!(en("Wed 10/03/27 14:00").unwrap(), "2027-03-10T14:00");
        assert_eq!(en("5 Dec 2027").unwrap(), "2027-12-05");
        // German: dots, day first, month names.
        assert_eq!(de("10.03.2027").unwrap(), "2027-03-10");
        assert_eq!(de("10.03.27 14:00").unwrap(), "2027-03-10T14:00");
        assert_eq!(de("10. März 2027").unwrap(), "2027-03-10");
        assert_eq!(de("3. Okt 2027").unwrap(), "2027-10-03");
        assert_eq!(de("Mi 10.03.27").unwrap(), "2027-03-10");
        assert_eq!(de("24. Dezember 2027").unwrap(), "2027-12-24");
        // The dot means day first in en-US too.
        assert_eq!(us("10.03.2027").unwrap(), "2027-03-10");
        let e = de("morgen").unwrap_err().render(Lang::De);
        assert!(e.starts_with("Ungültiges Datum"), "{e}");
    }

    #[test]
    fn restricciones_escritas_a_mano() {
        let constraint_text = |s: &str| super::constraint_text(s, Lang::Es);
        assert_eq!(constraint_text("SNET 10/03/2027").unwrap(), Some(json!({"type": "SNET", "date": "2027-03-10"})));
        assert_eq!(constraint_text("snet:2027-03-10").unwrap(), Some(json!({"type": "SNET", "date": "2027-03-10"})));
        assert_eq!(constraint_text("MSO 2027-03-10 14:00").unwrap(), Some(json!({"type": "MSO", "date": "2027-03-10T14:00"})));
        assert_eq!(constraint_text("No comenzar antes del 10/03/2027").unwrap(), Some(json!({"type": "SNET", "date": "2027-03-10"})));
        assert_eq!(constraint_text("debe finalizar el 12/03/27").unwrap(), Some(json!({"type": "MFO", "date": "2027-03-12"})));
        assert_eq!(constraint_text("no después del 12/03/27").unwrap(), Some(json!({"type": "FNLT", "date": "2027-03-12"})));
        assert_eq!(constraint_text("ALAP").unwrap(), Some(json!({"type": "ALAP"})));
        assert_eq!(constraint_text("ASAP").unwrap(), None);
        assert_eq!(constraint_text("-").unwrap(), None);
        assert!(constraint_text("XYZ 10/03/2027").is_err());
        assert!(constraint_text("SNET").is_err());
        // MS Project names in English and German.
        let snet = Some(json!({"type": "SNET", "date": "2027-03-10"}));
        assert_eq!(super::constraint_text("Start No Earlier Than 03/10/2027", Lang::EnUs).unwrap(), snet);
        assert_eq!(super::constraint_text("Anfang nicht früher als 10.03.2027", Lang::De).unwrap(), snet);
        assert_eq!(super::constraint_text("Muss enden am 12.03.2027", Lang::De).unwrap(), Some(json!({"type": "MFO", "date": "2027-03-12"})));
        assert_eq!(super::constraint_text("finish no later than 12 March 2027", Lang::En).unwrap(), Some(json!({"type": "FNLT", "date": "2027-03-12"})));
        assert_eq!(super::constraint_text("As Late As Possible", Lang::En).unwrap(), Some(json!({"type": "ALAP"})));
        assert_eq!(super::constraint_text("So früh wie möglich", Lang::De).unwrap(), None);
        assert_eq!(constraint_name("SNET", Lang::En), "Start No Earlier Than");
        assert_eq!(constraint_name("SNET", Lang::De), "Anfang nicht früher als");
        assert_eq!(constraint_name("SNET", Lang::Es), "No comenzar antes del");
    }

    #[test]
    fn dos_dias_mas_al_restante_mueven_fin_y_sucesoras() {
        let doc = avance_plan();
        let before = crate::schedule_document(&doc, crate::Options::default()).unwrap().0;
        // The pending work (2 d) resumes at the status date (Wed 6, 00:00): Wed 6 and Thu 7. B: Fri 8, Mon 11, Tue 12.
        assert_eq!(dates(&before, "A").1, "2027-01-07T17:00");
        assert_eq!(dates(&before, "B"), ("2027-01-08T08:00".into(), "2027-01-12T17:00".into()));
        assert_eq!(before["computed"]["items"]["A"]["remainingMinutes"], 960);
        assert_eq!(before["computed"]["items"]["A"]["resume"], "2027-01-06T00:00");
        assert_eq!(before["computed"]["items"]["B"]["remainingMinutes"], 1440);
        // «We need 2 more days»: 4 d remain → Wed 6 to Mon 11. B: Tue 12 to Thu 14.
        let (ops, note) = remaining(&doc, &sch(&doc), "A", "+2d").unwrap();
        assert_eq!(ops[0]["value"], "P4D");
        assert!(note.is_none());
        let after = calc(&doc, &ops);
        assert_eq!(dates(&after, "A").1, "2027-01-11T17:00");
        assert_eq!(dates(&after, "B"), ("2027-01-12T08:00".into(), "2027-01-14T17:00".into()));
        // Absolute and negative relative.
        assert_eq!(remaining(&doc, &sch(&doc), "A", "3d").unwrap().0[0]["value"], "P3D");
        assert_eq!(remaining(&doc, &sch(&doc), "A", "-1d").unwrap().0[0]["value"], "P1D");
        assert_eq!(remaining(&doc, &sch(&doc), "A", "+4h").unwrap().0[0]["value"], "PT20H");
        assert!(remaining(&doc, &sch(&doc), "A", "-3d").is_err());
        // Not started, what remains is the duration: B goes from 3 d to 4 d.
        let (ops, note) = remaining(&doc, &sch(&doc), "B", "+1d").unwrap();
        assert_eq!(ops[0]["path"], "/items/B/duration");
        assert_eq!(ops[0]["value"], "P4D");
        assert!(note.is_some());
        assert!(remaining(&doc, &sch(&doc), "M", "1d").is_err());
        assert!(remaining(&doc, &sch(&doc), "F", "1d").is_err());
        // The same action via `progress`.
        assert_eq!(progress(&doc, &sch(&doc), "A", None, Some("+2d"), None, None, Lang::Es).unwrap()[0]["value"], "P4D");
    }

    #[test]
    fn el_porcentaje_consume_el_restante_reestimado() {
        let mut doc = avance_plan();
        doc["items"][0]["remainingDuration"] = json!("P4D");
        // From 50 % to 75 % of 4 d: 1 d more done, taken from the 4 d pending.
        let ops = progress(&doc, &sch(&doc), "A", Some(75), None, None, None, Lang::Es).unwrap();
        assert_eq!(ops.iter().find(|o| o["path"] == "/items/A/remainingDuration").unwrap()["value"], "P3D");
        // Lowering the percentage gives it back.
        let ops = progress(&doc, &sch(&doc), "A", Some(25), None, None, None, Lang::Es).unwrap();
        assert_eq!(ops.iter().find(|o| o["path"] == "/items/A/remainingDuration").unwrap()["value"], "P5D");
        // Without re-estimated remaining, the percentage only changes the percentage.
        let ops = progress(&avance_plan(), &sch(&avance_plan()), "A", Some(75), None, None, None, Lang::Es).unwrap();
        assert_eq!(ops.len(), 1);
    }

    #[test]
    fn mover_filas() {
        // F (summary task) with A and B inside; C at the top level.
        let doc = json!({"hitos": "0.1", "project": {"start": "2027-01-04"},
            "items": [{"id": "F", "type": "summary"}, {"id": "A", "type": "task", "duration": "P1D", "parent": "F"},
                      {"id": "B", "type": "task", "duration": "P1D", "parent": "F"}, {"id": "C", "type": "task", "duration": "P1D"}],
            "links": [{"from": "A", "to": "C", "type": "FS"}]});
        let order = |d: &Value| crate::model::outline_order(d).join(" ");
        let mv = |d: &Value, id: &str, t: &str, after: bool| {
            crate::ops::apply(d, &move_item(d, id, t, if after { MoveTo::After } else { MoveTo::Before }).unwrap()).unwrap()
        };
        // C before A: goes into F.
        let d = mv(&doc, "C", "A", false);
        assert_eq!((order(&d), d["items"][1]["parent"].clone()), ("F C A B".into(), json!("F")));
        // F after C: takes A and B with it; links do not change.
        let d = mv(&doc, "F", "C", true);
        assert_eq!(order(&d), "C F A B");
        assert_eq!(d["links"], doc["links"]);
        // B at the very top, before F: leaves F, which keeps A.
        let d = mv(&doc, "B", "F", false);
        assert_eq!(order(&d), "B F A C");
        assert!(d["items"][0].get("parent").is_none());
        // A summary task cannot go inside itself.
        assert_eq!(move_item(&doc, "F", "A", MoveTo::After).unwrap_err().key, "edit.move_inside");
        assert_eq!(move_item(&doc, "F", "F", MoveTo::Into).unwrap_err().key, "edit.move_inside");
        // B inside C: C becomes a summary task (no duration) and B stays in it.
        let d = crate::ops::apply(&doc, &move_item(&doc, "B", "C", MoveTo::Into).unwrap()).unwrap();
        assert_eq!(order(&d), "F A C B");
        let c = d["items"].as_array().unwrap().iter().find(|x| x["id"] == "C").unwrap();
        assert_eq!((c["type"].clone(), c.get("duration")), (json!("summary"), None));
        // C inside F: at the end of what it contains.
        let d = crate::ops::apply(&doc, &move_item(&doc, "C", "F", MoveTo::Into).unwrap()).unwrap();
        assert_eq!(order(&d), "F A B C");
        // F without items becomes a 1 d task again.
        let d = mv(&mv(&doc, "A", "C", true), "B", "C", true);
        assert_eq!((order(&d), d["items"][0]["type"].clone(), d["items"][0]["duration"].clone()), ("F C B A".into(), json!("task"), json!("P1D")));
    }

    #[test]
    fn mover_varias_filas() {
        // F (summary task) with A and B; G (summary task) with D; C standalone.
        let doc = json!({"hitos": "0.1", "project": {"start": "2027-01-04"},
            "items": [{"id": "F", "type": "summary"}, {"id": "A", "type": "task", "duration": "P1D", "parent": "F"},
                      {"id": "B", "type": "task", "duration": "P1D", "parent": "F"}, {"id": "C", "type": "task", "duration": "P1D"},
                      {"id": "G", "type": "summary"}, {"id": "D", "type": "task", "duration": "P1D", "parent": "G"}],
            "links": []});
        let order = |d: &Value| crate::model::outline_order(d).join(" ");
        // C and A (in that selection order) before D: they stay in row order, A then C, inside G.
        let d = crate::ops::apply(&doc, &move_items(&doc, &["C", "A"], "D", MoveTo::Before).unwrap()).unwrap();
        assert_eq!(order(&d), "F B G A C D");
        // F and its child A selected: A goes with F. F after D, inside G.
        let d = crate::ops::apply(&doc, &move_items(&doc, &["A", "F"], "D", MoveTo::After).unwrap()).unwrap();
        assert_eq!(order(&d), "C G D F A B");
        // A and B out of F: F is left empty and becomes a task again.
        let d = crate::ops::apply(&doc, &move_items(&doc, &["A", "B"], "C", MoveTo::Into).unwrap()).unwrap();
        assert_eq!(order(&d), "F C A B G D");
        assert_eq!(d["items"].as_array().unwrap().iter().find(|x| x["id"] == "F").unwrap()["type"], "task");
        // Cannot drop inside one of the selected.
        assert_eq!(move_items(&doc, &["C", "F"], "B", MoveTo::Before).unwrap_err().key, "edit.move_inside");
    }

    #[test]
    fn pegar_filas_con_jerarquia_y_relaciones() {
        let doc = json!({"hitos": "0.1", "project": {"start": "2027-01-04"},
            "items": [{"id": "T1", "type": "task", "duration": "P1D"}, {"id": "T2", "type": "task", "duration": "P1D"}],
            "links": [], "resources": [{"id": "ana"}]});
        // A phase with two linked tasks, the second with Ana and the first at 50 % (not copied).
        let rows = vec![json!({"id": "F1", "type": "summary", "name": "Fase"}),
            json!({"id": "T1", "type": "task", "name": "A", "duration": "P2D", "parent": "F1", "percentComplete": 50}),
            json!({"id": "T2", "type": "task", "name": "B", "duration": "P1D", "parent": "F1"})];
        let links = vec![json!({"from": "T1", "to": "T2", "type": "FS"}), json!({"from": "T9", "to": "T2"})];
        let asg = vec![json!({"task": "T2", "resource": "ana", "units": "50%"}), json!({"task": "T2", "resource": "pedro"})];
        let (ids, ops) = paste_rows(&doc, &rows, &links, &asg, Some("T1")).unwrap();
        assert_eq!(ids, vec!["F1", "T3", "T4"]);
        let d = crate::ops::apply(&doc, &ops).unwrap();
        assert_eq!(crate::model::outline_order(&d).join(" "), "T1 F1 T3 T4 T2");
        let item = |id: &str| d["items"].as_array().unwrap().iter().find(|x| x["id"] == id).unwrap().clone();
        assert_eq!(item("T3")["parent"], "F1");
        assert!(item("T3").get("percentComplete").is_none());
        assert_eq!(d["links"], json!([{"from": "T3", "to": "T4", "type": "FS"}]));
        assert_eq!(d["assignments"], json!([{"task": "T4", "resource": "ana", "units": "50%"}]));
        assert_eq!(set_deadline(&doc, "T1", "10/03/2027", Lang::Es).unwrap()[0]["value"], "2027-03-10");
        assert!(set_deadline(&doc, "T1", "", Lang::Es).unwrap().is_empty());
    }

    #[test]
    fn tarea_periodica() {
        let doc = json!({"hitos": "0.1", "project": {"start": "2027-01-04"}, "items": [], "links": []});
        // Every month from 31 January: 28 February and 31 March.
        let (f, ops) = add_recurring(&doc, "Informe", "2h", "month", 1, "2027-01-31", 3, None, Lang::Es).unwrap();
        assert_eq!(f, "F1");
        let d = crate::ops::apply(&doc, &ops).unwrap();
        let dates: Vec<String> = d["items"].as_array().unwrap()[1..].iter().map(|x| x["constraint"]["date"].as_str().unwrap().to_string()).collect();
        assert_eq!(dates, vec!["2027-01-31", "2027-02-28", "2027-03-31"]);
        assert_eq!(d["items"][1]["name"], "Informe 1");
        assert_eq!(d["items"][1]["duration"], "PT2H");
        // Every two weeks.
        let (_, ops) = add_recurring(&doc, "Reunión", "1h", "week", 2, "04/01/2027", 2, None, Lang::Es).unwrap();
        assert_eq!(ops[2]["value"]["constraint"]["date"], "2027-01-18");
        assert!(add_recurring(&doc, "x", "1d", "week", 1, "2027-01-04", 0, None, Lang::Es).is_err());
    }

    #[test]
    fn sangrar_varias_filas() {
        // A, B, C standalone: indenting B and C puts them in A (which becomes a summary task), in their order.
        let doc = json!({"hitos": "0.1", "project": {"start": "2027-01-04"},
            "items": [{"id": "A", "type": "task", "duration": "P1D"}, {"id": "B", "type": "task", "duration": "P1D"},
                      {"id": "C", "type": "task", "duration": "P1D"}], "links": []});
        let parent = |d: &Value, id: &str| d["items"].as_array().unwrap().iter().find(|x| x["id"] == id).unwrap()["parent"].clone();
        let d = crate::ops::apply(&doc, &indent_many(&doc, &["C", "B"], false).unwrap()).unwrap();
        assert_eq!((parent(&d, "B"), parent(&d, "C")), (json!("A"), json!("A")));
        assert_eq!(crate::model::outline_order(&d).join(" "), "A B C");
        // Outdenting both: they return to their level in the same order and A becomes a task again.
        let e = crate::ops::apply(&d, &indent_many(&d, &["B", "C"], true).unwrap()).unwrap();
        assert_eq!(crate::model::outline_order(&e).join(" "), "A B C");
        assert_eq!(parent(&e, "B"), Value::Null);
        assert_eq!(e["items"][0]["type"], "task");
        // The first row cannot be indented.
        assert!(indent_many(&doc, &["A", "B"], false).is_err());
    }

    #[test]
    fn bajar_de_100_reabre_la_tarea() {
        // A (4 d, started Mon 4) at 100 %: actual finish Thu 7 at 17:00.
        let doc = avance_plan();
        let ops = progress(&doc, &sch(&doc), "A", Some(100), None, None, None, Lang::Es).unwrap();
        let done = crate::ops::apply(&doc, &ops).unwrap();
        assert_eq!(done["items"][0]["actualFinish"], "2027-01-07T17:00");
        // Going back to 50 % removes the actual finish: with status on Wed 6, 2 d remain (Wed 6 and Thu 7).
        let ops = progress(&done, &sch(&done), "A", Some(50), None, None, None, Lang::Es).unwrap();
        assert!(ops.contains(&op("remove", "/items/A/actualFinish", None)));
        let d = calc(&done, &ops);
        assert_eq!(d["items"][0]["percentComplete"], 50);
        assert!(d["items"][0].get("actualFinish").is_none());
        assert_eq!(dates(&d, "A").1, "2027-01-07T17:00");
    }

    #[test]
    fn escribir_el_fin() {
        let set_finish = |d: &Value, s: &Schedule, id: &str, t: &str| super::set_finish(d, s, id, t, Lang::Es);
        let doc = avance_plan();
        // Started: remaining from the resume point (Wed 6, 00:00) to the end of Tue 12: Wed, Thu, Fri, Mon, Tue = 5 d.
        let (ops, _) = set_finish(&doc, &sch(&doc), "A", "12/01/2027").unwrap();
        assert_eq!(ops, vec![op("replace", "/items/A/remainingDuration", Some(json!("P5D")))]);
        assert_eq!(dates(&calc(&doc, &ops), "A").1, "2027-01-12T17:00");
        // With time: until Tue 12 at 12:00 = 4 d and 4 h.
        let (ops, _) = set_finish(&doc, &sch(&doc), "A", "12/01/2027 12:00").unwrap();
        assert_eq!(ops[0]["value"], "PT36H");
        assert!(set_finish(&doc, &sch(&doc), "A", "05/01/2027").is_err());
        // Not started: B starts Fri 8; finish Wed 13 → Fri, Mon, Tue, Wed = 4 d.
        let (ops, _) = set_finish(&doc, &sch(&doc), "B", "13/01/27").unwrap();
        assert_eq!(ops, vec![op("replace", "/items/B/duration", Some(json!("P4D")))]);
        assert_eq!(dates(&calc(&doc, &ops), "B"), ("2027-01-08T08:00".into(), "2027-01-13T17:00".into()));
        assert!(set_finish(&doc, &sch(&doc), "B", "07/01/2027").is_err());
        // Finished: the actual finish changes.
        let mut done = avance_plan();
        done["items"][0]["actualFinish"] = json!("2027-01-07");
        let (ops, _) = set_finish(&done, &sch(&done), "A", "08/01/2027").unwrap();
        assert_eq!(ops, vec![op("replace", "/items/A/actualFinish", Some(json!("2027-01-08")))]);
        assert!(set_finish(&done, &sch(&done), "A", "01/01/2027").is_err());
        // Milestone: SNET; summary task: error.
        assert_eq!(set_finish(&doc, &sch(&doc), "M", "20/01/2027").unwrap().0[0]["value"], json!({"type": "SNET", "date": "2027-01-20"}));
        assert!(set_finish(&doc, &sch(&doc), "F", "20/01/2027").is_err());
    }

    #[test]
    fn escribir_el_inicio() {
        let set_start = |d: &Value, id: &str, t: &str| super::set_start(d, id, t, Lang::Es);
        let doc = avance_plan();
        // Not started: SNET that day; B moves from Fri 8 to Fri 15 08:00 (Fri 15, Mon 18, Tue 19).
        let (ops, note) = set_start(&doc, "B", "15/01/2027").unwrap();
        assert_eq!(ops, vec![op("replace", "/items/B/constraint", Some(json!({"type": "SNET", "date": "2027-01-15"})))]);
        assert!(note.is_none());
        let d = calc(&doc, &ops);
        assert_eq!(dates(&d, "B"), ("2027-01-15T08:00".into(), "2027-01-19T17:00".into()));
        // Removing it with «-» goes back to ASAP.
        let (ops, _) = set_start(&d, "B", "-").unwrap();
        assert_eq!(ops, vec![op("remove", "/items/B/constraint", None)]);
        assert!(set_start(&doc, "B", "").unwrap().0.is_empty());
        // Replacing another constraint gives a warning.
        let mut mso = avance_plan();
        mso["items"][1]["constraint"] = json!({"type": "MSO", "date": "2027-01-11"});
        let note = set_start(&mso, "B", "2027-01-12 13:00").unwrap().1.unwrap();
        assert_eq!(note.render(Lang::Es), "Se reemplaza la restricción MSO 2027-01-11 por SNET 2027-01-12T13:00");
        assert_eq!(note.render(Lang::En), "Constraint MSO 2027-01-11 is replaced by SNET 2027-01-12T13:00");
        // Started: the actual start changes.
        let (ops, note) = set_start(&doc, "A", "05/01/2027").unwrap();
        assert_eq!(ops, vec![op("replace", "/items/A/actualStart", Some(json!("2027-01-05")))]);
        assert!(note.is_some());
        assert!(set_start(&doc, "F", "05/01/2027").is_err());
        assert!(set_start(&doc, "B", "32/01/2027").is_err());
    }

    #[test]
    fn duracion_relativa_y_avance_con_fechas() {
        let doc = avance_plan();
        assert_eq!(duration_change(&sch(&doc), "B", "+2d").unwrap(), "P5D");
        assert_eq!(duration_change(&sch(&doc), "B", "-1d").unwrap(), "P2D");
        assert_eq!(duration_change(&sch(&doc), "B", "4h").unwrap(), "PT4H");
        assert!(duration_change(&sch(&doc), "B", "-4d").is_err());
        // Actual dates typed by hand; «-» removes the actual start and all progress.
        let ops = progress(&doc, &sch(&doc), "B", None, None, Some("12/01/27"), Some("14/01/27"), Lang::Es).unwrap();
        assert_eq!(ops[0]["value"], "2027-01-12");
        assert_eq!(ops[1]["value"], "2027-01-14");
        assert!(progress(&doc, &sch(&doc), "B", None, None, Some("14/01/27"), Some("12/01/27"), Lang::Es).is_err());
        let ops = progress(&doc, &sch(&doc), "A", None, None, Some("-"), None, Lang::Es).unwrap();
        assert_eq!(ops, vec![op("remove", "/items/A/actualStart", None), op("remove", "/items/A/percentComplete", None)]);
        let mut done = avance_plan();
        done["items"][0]["actualFinish"] = json!("2027-01-07");
        assert_eq!(progress(&done, &sch(&done), "A", None, None, None, Some("-"), Lang::Es).unwrap(), vec![op("remove", "/items/A/actualFinish", None)]);
    }

    #[test]
    fn desfase_de_cada_relacion() {
        // Two predecessors of C: A (2 d) with FS+1d and B (3 d) with FS. A finishes Tue 5 → +1 d = Thu 7; B finishes Wed 6 → Thu 7.
        let doc = json!({"hitos": "0.1", "project": {"start": "2027-01-04"},
            "items": [{"id": "A", "type": "task", "duration": "P2D"}, {"id": "B", "type": "task", "duration": "P3D"},
                      {"id": "C", "type": "task", "duration": "P1D"}, {"id": "D", "type": "task", "duration": "P1D"}],
            "links": [{"from": "A", "to": "C", "type": "FS", "lag": "P1D"}, {"from": "B", "to": "C", "type": "FS"},
                      {"from": "C", "to": "D", "type": "FS"}]});
        assert_eq!(dates(&calc(&doc, &[]), "C").0, "2027-01-07T08:00");
        // A's lag to 3 d: A finishes Tue 5 → Wed, Thu, Fri of lag → C on Mon 11; D on Tue 12.
        let ops = set_link(&doc, "A", "C", None, Some("3d")).unwrap();
        assert_eq!(ops, vec![op("replace", "/links/A/C/lag", Some(json!("P3D")))]);
        let d = calc(&doc, &ops);
        assert_eq!(dates(&d, "C").0, "2027-01-11T08:00");
        assert_eq!(dates(&d, "D").0, "2027-01-12T08:00");
        // 1 d lead on B: B finishes Wed 6 → Thu 7 − 1 d = Wed 6; A (FS+1d) still drives: C on Thu 7.
        let ops = set_link(&doc, "B", "C", Some("SS"), Some("-1d")).unwrap();
        assert_eq!(ops.len(), 2);
        assert_eq!(dates(&calc(&doc, &ops), "C").0, "2027-01-07T08:00");
        assert_eq!(set_link(&doc, "A", "C", None, Some("0")).unwrap(), vec![op("remove", "/links/A/C/lag", None)]);
        assert_eq!(set_link(&doc, "A", "C", None, Some("+50 %")).unwrap()[0]["value"], "50%");
        assert_eq!(set_link(&doc, "A", "D", None, None).unwrap(), vec![op("add", "/links/A/D", Some(json!({"type": "FS"})))]);
        assert!(set_link(&doc, "A", "C", Some("XX"), None).is_err());
        assert!(set_link(&doc, "A", "A", None, None).is_err());
        assert!(set_link(&doc, "A", "C", None, Some("mucho")).is_err());
    }

    #[test]
    fn minutos_a_duracion() {
        assert_eq!(minutes_iso(960, 480), "P2D");
        assert_eq!(minutes_iso(600, 480), "PT10H");
        assert_eq!(minutes_iso(90, 480), "PT1H30M");
        assert_eq!(minutes_iso(840, 420), "P2D");
        assert_eq!(minutes_iso(0, 480), "PT0M");
    }
}

/// Saves (or re-saves) baseline `id` with the dates, durations and costs scheduled now.
/// With `only`, only those items; the rest of that baseline is kept. If the plan had no active one, this one becomes active.
pub fn baseline_save(doc: &Value, id: &str, name: Option<&str>, only: Option<&[String]>) -> Result<Vec<Value>, Msg> {
    let id = if id.trim().is_empty() { "BL0" } else { id.trim() };
    let name = name.map(str::trim).filter(|n| !n.is_empty());
    let out = crate::baseline::capture(doc, id, name, only).map_err(|d| {
        d.into_iter().find(|x| x.is_error()).map(|x| x.msg).unwrap_or_else(|| msg!("edit.baseline.bad"))
    })?;
    let bl = out["baselines"].as_array().into_iter().flatten().find(|b| b["id"] == id).cloned().unwrap_or(Value::Null);
    let exists = doc["baselines"].as_array().into_iter().flatten().any(|b| b["id"] == id);
    let mut ops = vec![if exists { op("replace", &format!("/baselines/{}", esc(id)), Some(bl)) } else { op("add", "/baselines/-", Some(bl)) }];
    if doc["project"]["baseline"] != out["project"]["baseline"] {
        ops.push(op("add", "/project/baseline", Some(out["project"]["baseline"].clone())));
    }
    Ok(ops)
}

/// Chooses which baseline the plan is compared against.
pub fn baseline_active(doc: &Value, id: &str) -> Result<Vec<Value>, Msg> {
    if !doc["baselines"].as_array().into_iter().flatten().any(|b| b["id"] == id) {
        return Err(msg!("edit.baseline.missing", id = id));
    }
    Ok(vec![op("add", "/project/baseline", Some(json!(id)))])
}

// References between projects (§5.5).

/// When linking an own item with `proyecto#clave`, it is published (if it was not) so that the other
/// plan sees the dependency: `delivers` if ours is the predecessor, `needs` if it is the successor.
fn auto_publish(doc: &Value, own: &str, other: &str, own_is_pred: bool) -> Option<Value> {
    auto_publish_with(doc, own, other, own_is_pred, &BTreeSet::new())
}

fn auto_publish_with(doc: &Value, own: &str, other: &str, own_is_pred: bool, also_taken: &BTreeSet<String>) -> Option<Value> {
    // The other end is from another plan: `ref#clave` or `ref:id` of a declared reference.
    let external = other.contains('#') || other.split_once(':').is_some_and(|(p, _)| reference_of(doc, p).is_some());
    if !external || own.contains('#') {
        return None;
    }
    let (_, it) = find(doc, own)?;
    if it.get("publish").is_some() {
        return None;
    }
    let mut v = json!({"key": free_key(doc, it["name"].as_str().unwrap_or(own), own, also_taken), "as": if own_is_pred { "delivers" } else { "needs" }});
    if !own_is_pred {
        v["from"] = json!(other);
    }
    Some(op("add", &format!("/items/{}/publish", esc(own)), Some(v)))
}

/// Free public key from the name: «Piezas en obra» gives `piezas-en-obra`.
fn free_key(doc: &Value, name: &str, id: &str, also_taken: &BTreeSet<String>) -> String {
    let base = Some(slug(name)).filter(|x| !x.is_empty()).unwrap_or_else(|| slug(id));
    let base = if base.is_empty() { "hito".to_string() } else { base };
    let taken = |k: &str| also_taken.contains(k) || doc["items"].as_array().into_iter().flatten().any(|x| x["publish"]["key"] == k);
    if !taken(&base) {
        return base;
    }
    (2..).map(|n| format!("{base}-{n}")).find(|k| !taken(k)).unwrap_or(base)
}

/// Publishes an own item as an interface milestone. Without `key`, it is derived from the name; without `as_`,
/// the one it had or `delivers`. Publishing it again changes its key or its direction.
pub fn publish(doc: &Value, id: &str, key: Option<&str>, as_: Option<&str>) -> Result<Vec<Value>, Msg> {
    let id = item_ref(doc, id)?;
    let (_, it) = find(doc, &id).ok_or_else(|| msg!("edit.no_task", id = &id))?;
    let as_ = as_.unwrap_or_else(|| it["publish"]["as"].as_str().unwrap_or("delivers"));
    if !matches!(as_, "delivers" | "needs") {
        return Err(msg!("edit.bad_publish_as", value = as_));
    }
    let key = match key.map(str::trim).filter(|k| !k.is_empty()) {
        Some(k) if k.contains([':', '#', '/', '~']) => return Err(msg!("edit.bad_key", key = k)),
        Some(k) if doc["items"].as_array().into_iter().flatten().any(|x| x["publish"]["key"] == k && x["id"] != id.as_str()) => {
            return Err(msg!("edit.key_taken", key = k))
        }
        Some(k) => k.to_string(),
        None => it["publish"]["key"].as_str().map(String::from).unwrap_or_else(|| free_key(doc, it["name"].as_str().unwrap_or(&id), &id, &BTreeSet::new())),
    };
    let mut v = json!({"key": key, "as": as_});
    if let Some(f) = it["publish"]["from"].as_str().filter(|_| as_ == "needs") {
        v["from"] = json!(f);
    }
    Ok(vec![op("add", &format!("/items/{}/publish", esc(&id)), Some(v))])
}

/// Stops publishing an item: plans linked to it will see the link broken.
pub fn unpublish(doc: &Value, id: &str) -> Result<Vec<Value>, Msg> {
    let id = item_ref(doc, id)?;
    let (_, it) = find(doc, &id).ok_or_else(|| msg!("edit.no_task", id = &id))?;
    if it.get("publish").is_none() {
        return Err(msg!("edit.not_published_own", id = &id));
    }
    Ok(vec![op("remove", &format!("/items/{}/publish", esc(&id)), None)])
}

/// Publishes at once the own items that already have links with other plans.
pub fn publish_suggested(doc: &Value) -> Vec<Value> {
    let mut ops: Vec<Value> = vec![];
    let mut keys: BTreeSet<String> = BTreeSet::new();
    let mut done: BTreeSet<String> = BTreeSet::new();
    for l in doc["links"].as_array().into_iter().flatten() {
        let (a, b) = (l["from"].as_str().unwrap_or(""), l["to"].as_str().unwrap_or(""));
        let (own, other, pred) = if b.contains('#') { (a, b, true) } else { (b, a, false) };
        if done.contains(own) {
            continue;
        }
        if let Some(o) = auto_publish_with(doc, own, other, pred, &keys) {
            keys.insert(o["value"]["key"].as_str().unwrap_or("").to_string());
            done.insert(own.to_string());
            ops.push(o);
        }
    }
    ops
}

/// Free short name for a reference, from the other plan's name («Montaje eléctrico» gives `montaje-electrico`).
pub fn reference_name(doc: &Value, name: &str) -> String {
    let base = Some(slug(name)).filter(|x| !x.is_empty()).unwrap_or_else(|| "proyecto".into());
    let taken = |k: &str| reference_of(doc, k).is_some() || find(doc, k).is_some();
    if !taken(&base) {
        return base;
    }
    (2..).map(|n| format!("{base}-{n}")).find(|k| !taken(k)).unwrap_or(base)
}

/// Adds a reference to another plan: `name` is its local short name (the one in `name#clave`), `project`
/// the other plan's `project.id`. `cache` is what is seen of it now (`reference::view` plus
/// `readAt`), so it is shown even if its file cannot be read later.
pub fn reference_add(doc: &Value, name: &str, project: &str, source: &str, cache: Option<Value>, manual: bool) -> Result<Vec<Value>, Msg> {
    let name = name.trim();
    if name.is_empty() || name.contains([':', '#', '/', '~']) {
        return Err(msg!("edit.bad_reference", project = name));
    }
    if project.trim().is_empty() {
        return Err(msg!("edit.reference_no_id"));
    }
    if doc["project"]["id"] == project {
        return Err(msg!("edit.reference_self"));
    }
    if reference_of(doc, name).is_some() {
        return Err(msg!("edit.reference_exists", project = name));
    }
    if let Some(r) = doc["references"].as_array().into_iter().flatten().find(|r| r["project"] == project) {
        return Err(msg!("edit.reference_exists", project = r["id"].as_str().unwrap_or(project)));
    }
    if find(doc, name).is_some() {
        return Err(msg!("edit.reference_id_taken", project = name));
    }
    let mut v = json!({"id": name, "project": project, "source": source});
    if manual {
        v["refresh"] = json!("manual");
    }
    if let Some(c) = cache {
        v["cache"] = c;
    }
    Ok(vec![op("add", "/references/-", Some(v))])
}

/// Removes a reference and the links with that plan.
pub fn reference_remove(doc: &Value, project: &str) -> Result<Vec<Value>, Msg> {
    reference_of(doc, project).ok_or_else(|| msg!("edit.no_reference", project = project))?;
    let pre = format!("{project}#");
    let mut ops: Vec<Value> = doc["links"].as_array().into_iter().flatten()
        .filter(|l| [&l["from"], &l["to"]].iter().any(|e| e.as_str().is_some_and(|x| x.starts_with(&pre))))
        .map(|l| op("remove", &format!("/links/{}/{}", esc(l["from"].as_str().unwrap_or("")), esc(l["to"].as_str().unwrap_or(""))), None))
        .collect();
    ops.push(op("remove", &format!("/references/{}", esc(project)), None));
    Ok(ops)
}

/// Saves what was just seen of a referenced plan. If nothing changed except the read time, there is no operation.
pub fn reference_cache(doc: &Value, project: &str, cache: Value) -> Result<Vec<Value>, Msg> {
    let r = reference_of(doc, project).ok_or_else(|| msg!("edit.no_reference", project = project))?;
    if ["items", "name", "start", "finish"].iter().all(|k| r["cache"][k] == cache[k]) {
        return Ok(vec![]);
    }
    Ok(vec![op("add", &format!("/references/{}/cache", esc(project)), Some(cache))])
}
