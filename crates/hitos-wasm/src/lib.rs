// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! WASM interface without link dependencies: JSON in and out.
//! The result is returned as `[u32 length LE][UTF-8 bytes]`.
//!
//! `hitos_call` takes `{"fn": …}` and returns `{"ok": true, …}` or `{"ok": false, "diagnostics": […]}`:
//!   schedule {document}                    → document (with computed), diagnostics
//!   apply    {document, ops}               → recalculated document, diagnostics
//!   edit     {action, document, …, apply?} → ops not applied; with `apply: true`, also document and diagnostics
//!   review   {document, options?}          → findings, summary, options (plan review, `hitos_core::review`);
//!            `options`: maxDurationDays, maxLagDays, nearCriticalDays, projectSlipDays, milestoneSlipDays,
//!            progressTolerance, groupAbove, deadlineClasses, ignore, only [categories], min (error|warning|info)
//! `edit` actions: predecessors {task, text}, resources {task, text}, duration {text, task?},
//! indent {id}, outdent {id}, progress {id, pct?, remaining?, start?, finish?}, update_through {status},
//! next_id {prefix}, add_item {after? | below? | before?, type?, name?, duration?, items?: [{name, duration?, type?}]}
//! → `id` (the first) and `ids`; chain {ids} links in an FS chain by row order; unlink {ids} removes
//! the links between them (with only one, all of its links).
//! `duration` with `task` accepts relative (`+2d`, `-1d`); returns `value`, the resulting ISO duration.
//! Dates (text `10/03/2027`, `10/03/27`, `2027-03-10`, with optional time `14:00`; `-` or empty removes):
//!   set_start  {id, text} → not started, SNET constraint; started, actual start; `-` goes back to ASAP
//!   set_finish {id, text} → not started, duration; started, remaining duration; finished, actual finish
//!   remaining  {id, text} → absolute (`3d`) or relative (`+2d`) remaining duration; not started, the duration
//!   constraint {id, text} → `SNET 10/03/2027`, `MSO 2027-03-10 14:00`, `ALAP`, `no comenzar antes del …`; `-` removes
//!   The first three also return `note` when a warning is due (e.g. another constraint is replaced).
//!   progress accepts actual dates written the same way, `-` to clear them, and relative `remaining`.
//!   link {from, to, type?, lag?} → creates or changes a link; `lag` written `2d`, `-1d` (lead), `4h`, `50%`;
//!         empty or `0` removes it. What is not given is kept (new: FS without lag).
//!   parse_date {text} → `value`, the normalized date (`2027-03-10` or `2027-03-10T14:00`).
//! Calendars (`shifts` is a list `["08:00-12:00", …]` or a text `"8-12, 13-17"`; empty = non-working):
//!   new_calendar {name, id?, base?, preset?}           → also `id` of the new calendar
//!   calendar_week {calendar, day (1-7 or "vie"), shifts} → that day's own schedule; `shifts: null` removes it
//!   exception {calendar, date, to?, yearly?, shifts?, name?} → adds or replaces (same day or range)
//!   remove_exception {calendar, date?, name?}           import_ics {calendar, text}
//! Resources:
//!   absence {resource, from, to?, shifts?, name?}       → creates `res-<id>` if the resource has no calendar of its own
//!   availability {resource, periods: [{from?, to?, units}]} replaces the list ([] removes it);
//!   availability {resource, from?, to?, units}          appends a period.
//! Sharing (copy without sensitive data; the received document does not change):
//!   share {document, without?: ["costos", …]} → recalculated document and report (text lines).
//!         Without `without`, the default categories; with `without`, exactly those.
//!   share_categories {}                        → categories [{id, name, label, default}] (`name`: name in the language)
//!
//! MS Project:
//!   export_mspdi {document} → xml and report (what does not carry over exactly)
//!   import_mspdi {xml}      → scheduled document, diagnostics and the conversion report
//!
//! Language: every request accepts `"lang"` at the top level (`"en"`, `"es"`, `"de"`, also `"en-US"`,
//! `"de-DE"`…). Human-readable texts in the response (diagnostic `message`, `note`, `report`,
//! `label`, default names of new items) are in that language, and `lang` also decides the
//! day/month order of dates written with slashes (only `en-US` puts the month first). Without `lang`, Spanish,
//! for compatibility with earlier viewers. `HIT-` codes and the format are not translated.

mod catalog;

use hitos_core::edit;
use hitos_core::i18n::Catalog;
use hitos_core::ops::{self, esc, op};
use hitos_core::{msg, Lang, Msg};
use hitos_core::{parse_plan, schedule, schedule_document, Diagnostic, Options, Schedule};
use serde_json::{json, Map, Value};
use std::sync::OnceLock;

/// Language if the request has no `lang`.
pub const DEFAULT_LANG: Lang = Lang::Es;

/// Core catalog plus this interface's own texts.
fn cat() -> &'static Catalog {
    static C: OnceLock<Catalog> = OnceLock::new();
    C.get_or_init(|| Catalog::new(&[hitos_core::i18n::core_tables(), &[catalog::T]].concat()))
}

fn diag(m: Msg, lang: Lang) -> Vec<Value> {
    vec![json!({"code": "HIT-P001", "severity": "error", "path": "", "message": m.render_with(lang, cat())})]
}

fn diags(d: &[Diagnostic], lang: Lang) -> Vec<Value> {
    d.iter().map(|x| x.to_json(lang)).collect()
}

fn bad_json(e: impl std::fmt::Display, lang: Lang) -> Value {
    json!({"code": "HIT-S001", "severity": "error", "path": "", "message": msg!("wasm.bad_json", error = e).render_with(lang, cat())})
}

/// Language of a request: its `lang`, or `DEFAULT_LANG`.
fn lang_of(req: &Value) -> Lang {
    req.get("lang").and_then(Value::as_str).and_then(Lang::parse).unwrap_or(DEFAULT_LANG)
}

/// Processes a document as text. Does not depend on the compilation target. Without a request there is no
/// `lang`: texts are in `DEFAULT_LANG` (the `hitos_call` API with `fn: "schedule"` does accept it).
pub fn schedule_json(input: &str) -> String {
    let lang = DEFAULT_LANG;
    let result = match serde_json::from_str::<Value>(input) {
        Err(e) => json!({"ok": false, "diagnostics": [bad_json(e, lang)]}),
        Ok(doc) => match schedule_document(&doc, Options::default()) {
            Ok((out, d)) => json!({"ok": true, "document": out, "diagnostics": diags(&d, lang)}),
            Err(d) => json!({"ok": false, "diagnostics": diags(&d, lang)}),
        },
    };
    result.to_string()
}

/// Generic entry point: a JSON request and its JSON response.
pub fn call_json(input: &str) -> String {
    let out = match serde_json::from_str::<Value>(input) {
        Err(e) => Err(vec![bad_json(e, DEFAULT_LANG)]),
        Ok(req) => call(&req, lang_of(&req)),
    };
    match out {
        Ok(mut v) => {
            v["ok"] = json!(true);
            v.to_string()
        }
        Err(d) => json!({"ok": false, "diagnostics": d}).to_string(),
    }
}

fn recalc(doc: &Value, lang: Lang) -> Result<Value, Vec<Value>> {
    schedule_document(doc, Options::default())
        .map(|(document, d)| json!({"document": document, "diagnostics": diags(&d, lang)}))
        .map_err(|d| diags(&d, lang))
}

fn sched(doc: &Value, lang: Lang) -> Result<Schedule, Vec<Value>> {
    let (plan, d) = parse_plan(&hitos_core::reference::calculable(doc));
    let plan = plan.ok_or_else(|| diags(&d.into_iter().filter(Diagnostic::is_error).collect::<Vec<_>>(), lang))?;
    schedule(plan, Options::default()).map_err(|d| diags(&d, lang))
}

fn apply_and_recalc(doc: &Value, list: &[Value], lang: Lang) -> Result<Value, Vec<Value>> {
    let (document, d) = ops::apply_scheduled(doc, list).map_err(|d| diags(&d, lang))?;
    Ok(json!({"document": document, "diagnostics": diags(&d, lang)}))
}

fn call(req: &Value, lang: Lang) -> Result<Value, Vec<Value>> {
    let doc = &req["document"];
    let diag = move |m: Msg| diag(m, lang);
    let text = |k: &str| req[k].as_str().ok_or_else(|| diag(msg!("wasm.missing", field = k)));
    match req["fn"].as_str().unwrap_or("") {
        "schedule" => recalc(doc, lang),
        "review" => {
            use hitos_core::review::{review, ReviewOptions};
            let opt = ReviewOptions::from_json(req.get("options").unwrap_or(&Value::Null)).map_err(diag)?;
            review(doc, &opt, lang).map_err(|d| diags(&d, lang))
        }
        "share" => {
            use hitos_core::share::{redact, ShareOptions};
            let opt = match req.get("without") {
                None | Some(Value::Null) => ShareOptions::default(),
                Some(v) => {
                    let list: Vec<&str> = v.as_array().ok_or_else(|| diag(msg!("wasm.without_list")))?.iter().filter_map(Value::as_str).collect();
                    ShareOptions::only(&list).map_err(diag)?
                }
            };
            let (document, report) = redact(doc, &opt, lang).map_err(|d| diags(&d, lang))?;
            Ok(json!({"document": document, "report": report, "without": opt.without}))
        }
        "share_categories" => Ok(json!({"categories": hitos_core::share::CATEGORIES.iter()
            .map(|(id, label, def)| json!({"id": id, "name": hitos_core::share::category_name(lang, id),
                "label": hitos_core::i18n::t(lang, label), "default": def}))
            .collect::<Vec<_>>()})),
        // Resource usage by period (§7.9): what the resource view and the picker draw.
        "usage" => {
            use hitos_core::usage::{usage, Step};
            let day = |k: &str| {
                req[k].as_str().and_then(hitos_core::calendar::parse_instant).map(|x| x.0.div_euclid(1440)).ok_or_else(|| diag(msg!("wasm.missing", field = k)))
            };
            let (from, to) = (day("from")?, day("to")?);
            let step = Step::parse(req["step"].as_str().unwrap_or("week")).ok_or_else(|| diag(msg!("wasm.missing", field = "step")))?;
            // An absurd range must not hang the browser: about 30 years at most.
            if to < from || to - from > 11000 {
                return Err(diag(msg!("wasm.missing", field = "to")));
            }
            let exclude: Vec<&str> = req["exclude"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            Ok(usage(&sched(doc, lang)?, from, to, step, &exclude))
        }
        // Cost by period (§7.9.1): what the cost view and the status report draw. Without a range, the
        // whole project (its costs and its baseline).
        "cost_periods" => {
            use hitos_core::usage::Step;
            let s = sched(doc, lang)?;
            let day = |k: &str| req[k].as_str().and_then(hitos_core::calendar::parse_instant).map(|x| x.0.div_euclid(1440));
            let Some((lo, hi)) = hitos_core::cost::cost_range(&s) else { return Ok(json!({"periods": [], "rows": []})) };
            let (from, to) = (day("from").unwrap_or(lo), day("to").unwrap_or(hi));
            let step = Step::parse(req["step"].as_str().unwrap_or("month")).ok_or_else(|| diag(msg!("wasm.missing", field = "step")))?;
            if to < from || to - from > 11000 {
                return Err(diag(msg!("wasm.missing", field = "to")));
            }
            Ok(hitos_core::cost::by_period(&s, from, to, step))
        }
        // Weekly overview (§7.14): what each person has this week and the next ones, with a status per task.
        // `today` (YYYY-MM-DD) is used when the plan has no status date: the engine has no clock.
        "week" | "week_eml" => {
            let s = sched(doc, lang)?;
            let today = req["today"].as_str().and_then(hitos_core::calendar::parse_instant).map(|x| x.0.div_euclid(1440));
            let weeks = req["weeks"].as_u64().map_or(hitos_core::week::DEFAULT_WEEKS, |n| n as usize);
            let v = hitos_core::week::week(doc, &s, today, weeks, lang).map_err(diag)?;
            if req["fn"] == "week" {
                return Ok(v);
            }
            let person = req["person"].as_str().ok_or_else(|| diag(msg!("wasm.missing", field = "person")))?;
            let role = hitos_core::week::Role::parse(req["role"].as_str().unwrap_or("owner")).ok_or_else(|| diag(msg!("wasm.missing", field = "role")))?;
            Ok(json!({"eml": hitos_core::week::eml(doc, &v, person, role, lang)}))
        }
        // Engine that computes: a cache written by another one is recalculated.
        "version" => Ok(json!({"engine": hitos_core::ENGINE})),
        // Export to MS Project (MSPDI) from the browser, with its report of what does not carry over exactly.
        "export_mspdi" => {
            let (xml, report) = hitos_core::mspdi_export::export_mspdi(doc, lang).map_err(|d| diags(&d, lang))?;
            Ok(json!({"xml": xml, "report": report.to_json(lang)}))
        }
        // Import from MS Project (MSPDI) in the browser: the scheduled document and the conversion report.
        "import_mspdi" => {
            let (imported, report) = hitos_core::mspdi::import_mspdi(text("xml")?, lang).map_err(diag)?;
            let mut v = recalc(&imported, lang)?;
            v["report"] = report.to_json(lang);
            Ok(v)
        }
        "apply" => {
            let list = ops::parse_ops(&req["ops"]).map_err(diag)?;
            apply_and_recalc(doc, &list, lang)
        }
        "edit" => {
            let id = || req["id"].as_str().or(req["task"].as_str()).ok_or_else(|| diag(msg!("wasm.missing", field = "id")));
            let mut extra = Map::new();
            let list: Vec<Value> = match req["action"].as_str().unwrap_or("") {
                "predecessors" => edit::set_predecessors(doc, id()?, text("text")?).map_err(diag)?,
                "successors" => edit::set_successors(doc, id()?, text("text")?).map_err(diag)?,
                "publish" => edit::publish(doc, id()?, req["key"].as_str(), req["as"].as_str()).map_err(diag)?,
                "unpublish" => edit::unpublish(doc, id()?).map_err(diag)?,
                "resources" => assign_text(doc, id()?, text("text")?).map_err(diag)?,
                "paste_rows" => {
                    let arr = |k: &str| req[k].as_array().cloned().unwrap_or_default();
                    let (ids, list) = edit::paste_rows(doc, &arr("rows"), &arr("links"), &arr("assignments"), req["below"].as_str()).map_err(diag)?;
                    extra.insert("ids".into(), json!(ids));
                    list
                }
                "deadline" => edit::set_deadline(doc, id()?, text("text")?, lang).map_err(diag)?,
                "add_recurring" => {
                    let n = |k: &str| req[k].as_u64().unwrap_or(0) as u32;
                    let (f, list) = edit::add_recurring(doc, req["name"].as_str().unwrap_or(""), text("duration")?, text("every")?, n("interval").max(1), text("from")?, n("count"), req["below"].as_str(), lang).map_err(diag)?;
                    extra.insert("id".into(), json!(f));
                    list
                }
                "assign" => {
                    let strs = |k: &str| req[k].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>();
                    let set = req["set"].as_array().cloned().unwrap_or_default();
                    assign_bulk(doc, &id_list(req).map_err(diag)?, &set, &strs("remove")).map_err(diag)?
                }
                "duration" => {
                    let t = text("text")?;
                    let v = match id() {
                        Ok(task) if t.trim().starts_with(['+', '-', '−']) => edit::duration_change(&sched(doc, lang)?, task, t).map_err(diag)?,
                        _ => edit::duration_text(t).map_err(diag)?,
                    };
                    extra.insert("value".into(), json!(v));
                    match id() {
                        Ok(t) => vec![op("replace", &format!("/items/{}/duration", esc(t)), Some(json!(v)))],
                        Err(_) => vec![],
                    }
                }
                "indent" | "outdent" => {
                    let out = req["action"] == "outdent";
                    match req["ids"].as_array() {
                        Some(_) => edit::indent_many(doc, &id_list(req).map_err(diag)?, out).map_err(diag)?,
                        None if out => edit::outdent(doc, id()?).map_err(diag)?,
                        None => edit::indent(doc, id()?).map_err(diag)?,
                    }
                }
                "move" => {
                    // One row (`id`) or several (`ids`).
                    let ids = if req["ids"].is_array() { id_list(req).map_err(diag)? } else { vec![id()?] };
                    let (t, to) = match (req["before"].as_str(), req["after"].as_str(), req["into"].as_str()) {
                        (Some(t), _, _) => (t, edit::MoveTo::Before),
                        (_, Some(t), _) => (t, edit::MoveTo::After),
                        (_, _, Some(t)) => (t, edit::MoveTo::Into),
                        _ => return Err(diag(msg!("wasm.missing", field = "before"))),
                    };
                    edit::move_items(doc, &ids, t, to).map_err(diag)?
                }
                "progress" => {
                    let s = sched(doc, lang)?;
                    let opt = |k: &str| req[k].as_str();
                    edit::progress(doc, &s, id()?, req["pct"].as_i64(), opt("remaining"), opt("start"), opt("finish"), lang).map_err(diag)?
                }
                "set_start" | "set_finish" | "remaining" => {
                    let t = req["text"].as_str().unwrap_or("");
                    let (list, note) = match req["action"].as_str().unwrap_or("") {
                        "set_start" => edit::set_start(doc, id()?, t, lang),
                        "set_finish" => edit::set_finish(doc, &sched(doc, lang)?, id()?, t, lang),
                        _ => edit::remaining(doc, &sched(doc, lang)?, id()?, t),
                    }
                    .map_err(diag)?;
                    if let Some(n) = note {
                        extra.insert("note".into(), json!(n.render_with(lang, cat())));
                    }
                    list
                }
                "link" => edit::set_link(doc, text("from")?, text("to")?, req["type"].as_str(), req["lag"].as_str()).map_err(diag)?,
                "baseline" => {
                    let only: Option<Vec<String>> = req["only"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect());
                    edit::baseline_save(doc, req["baseline"].as_str().unwrap_or("BL0"), req["name"].as_str(), only.as_deref()).map_err(diag)?
                }
                "baseline_active" => edit::baseline_active(doc, text("baseline")?).map_err(diag)?,
                "constraint" => edit::set_constraint(doc, id()?, req["text"].as_str().unwrap_or(""), lang).map_err(diag)?,
                "parse_date" => {
                    extra.insert("value".into(), json!(edit::date_text(text("text")?, lang).map_err(diag)?));
                    vec![]
                }
                "update_through" => {
                    let s = sched(doc, lang)?;
                    edit::update_through(doc, &s, text("status")?).map_err(diag)?
                }
                "next_id" => {
                    extra.insert("id".into(), json!(edit::next_id(doc, req["prefix"].as_str().unwrap_or("T"))));
                    vec![]
                }
                "add_item" => {
                    let (ids, list) = add_item(doc, req, lang).map_err(diag)?;
                    extra.insert("id".into(), json!(ids[0]));
                    extra.insert("ids".into(), json!(ids));
                    list
                }
                // Level resources (§7.13): delays that remove overallocations, or clear them.
                "level" => {
                    let r = hitos_core::leveling::level(doc).map_err(diag)?;
                    extra.insert("delayed".into(), json!(r.delayed));
                    extra.insert("unresolved".into(), json!(r.unresolved.iter().map(|(res, d)| json!({"resource": res, "day": d})).collect::<Vec<_>>()));
                    r.ops
                }
                "level_clear" => hitos_core::leveling::clear(doc),
                "chain" => edit::chain(doc, &id_list(req).map_err(diag)?).map_err(diag)?,
                "unlink" => edit::unchain(doc, &id_list(req).map_err(diag)?).map_err(diag)?,
                "new_calendar" => {
                    let o = |k: &str| req[k].as_str();
                    let (new_id, list) = edit::new_calendar(doc, o("id"), o("name").unwrap_or(""), o("base"), o("preset")).map_err(diag)?;
                    extra.insert("id".into(), json!(new_id));
                    list
                }
                "calendar_week" => {
                    let day = match &req["day"] {
                        Value::Number(n) => n.as_i64().unwrap_or(0),
                        Value::String(s) => *edit::weekdays_text(s, lang).map_err(diag)?.first().unwrap_or(&0),
                        _ => return Err(diag(msg!("wasm.missing", field = "day"))),
                    };
                    let sh = if req["shifts"].is_null() { None } else { Some(shifts(&req["shifts"]).map_err(diag)?) };
                    edit::calendar_week(doc, text("calendar")?, day, sh).map_err(diag)?
                }
                "exception" => {
                    let o = |k: &str| req[k].as_str();
                    let e = edit::exception_value(text("date")?, o("to"), req["yearly"].as_bool().unwrap_or(false), &shifts(&req["shifts"]).map_err(diag)?, o("name")).map_err(diag)?;
                    edit::add_exception(doc, text("calendar")?, e).map_err(diag)?
                }
                "remove_exception" => edit::remove_exception(doc, text("calendar")?, req["date"].as_str(), req["name"].as_str()).map_err(diag)?,
                "import_ics" => edit::import_ics(doc, text("calendar")?, text("text")?).map_err(diag)?,
                "absence" => {
                    let o = |k: &str| req[k].as_str();
                    edit::absence(doc, text("resource")?, text("from")?, o("to"), &shifts(&req["shifts"]).map_err(diag)?, o("name"), lang).map_err(diag)?
                }
                "availability" => match req["periods"].as_array() {
                    Some(p) => edit::set_availability(doc, text("resource")?, p).map_err(diag)?,
                    None => {
                        let units = match &req["units"] {
                            Value::String(s) => s.clone(),
                            Value::Number(n) => n.to_string(),
                            _ => return Err(diag(msg!("wasm.missing_units"))),
                        };
                        edit::add_availability(doc, text("resource")?, req["from"].as_str(), req["to"].as_str(), &units).map_err(diag)?
                    }
                },
                a => return Err(diag(msg!("wasm.unknown_action", action = format!("{a:?}")))),
            };
            let mut out = if req["apply"].as_bool().unwrap_or(false) { apply_and_recalc(doc, &list, lang)? } else { json!({}) };
            out["ops"] = json!(list);
            for (k, v) in extra {
                out[k.as_str()] = v;
            }
            Ok(out)
        }
        f => Err(diag(msg!("wasm.unknown_fn", name = format!("{f:?}")))),
    }
}

/// Schedule of a request: list of shifts or text; without it, a non-working day.
fn shifts(v: &Value) -> Result<Vec<String>, Msg> {
    let text = match v {
        Value::Null => return Ok(vec![]),
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().map(|x| x.as_str().unwrap_or("?")).collect::<Vec<_>>().join(","),
        x => return Err(msg!("wasm.bad_shifts", value = x)),
    };
    edit::shifts_text(&text)
}

/// New items: `after` (inside if it is a summary, beside it otherwise), `below` (beside it, after what it
/// contains), `before` (beside it, before) or, without a position, at the end. One (`type`, `name`, `duration`) or
/// several in a row (`items: [{name, duration?, type?}]`, e.g. pasted lines).
fn add_item<'a>(doc: &Value, req: &'a Value, lang: Lang) -> Result<(Vec<String>, Vec<Value>), Msg> {
    use edit::{NewItem, Place};
    fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
        v[k].as_str()
    }
    let at = match (s(req, "before"), s(req, "below"), s(req, "after")) {
        (Some(x), _, _) => Place::Before(x),
        (_, Some(x), _) => Place::Below(x),
        (_, _, Some(x)) => Place::After(x),
        _ => Place::End,
    };
    let one = |v: &'a Value| NewItem { kind: s(v, "type").unwrap_or("task"), name: s(v, "name"), duration: s(v, "duration") };
    let list: Vec<NewItem> = match req["items"].as_array() {
        Some(a) => a.iter().map(one).collect(),
        None => vec![one(req)],
    };
    edit::add_items(doc, &list, at, lang)
}

/// List of ids from a request.
fn id_list(req: &Value) -> Result<Vec<&str>, Msg> {
    req["ids"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).ok_or_else(|| msg!("wasm.missing", field = "ids"))
}

/// Resources column with MS Project syntax: `ana[50%]; montajes; hormigon[12,5]`.
/// In brackets go the units (work), the quantity (material) or the amount (cost).
/// Replaces all of the task's assignments.
pub fn assign_text(doc: &Value, task: &str, text: &str) -> Result<Vec<Value>, Msg> {
    doc["items"].as_array().into_iter().flatten().find(|x| x["id"] == task).ok_or_else(|| msg!("edit.not_found", id = task))?;
    let resources: Vec<&Value> = doc["resources"].as_array().into_iter().flatten().collect();
    let lower = |v: &Value| v.as_str().unwrap_or("").to_lowercase();
    // Commas inside brackets are decimals, not separators.
    let mut toks = vec![String::new()];
    let mut depth = 0;
    for c in text.chars() {
        match c {
            '[' => depth += 1,
            ']' => depth -= 1,
            ';' | ',' if depth == 0 => {
                toks.push(String::new());
                continue;
            }
            _ => {}
        }
        toks.last_mut().unwrap().push(c);
    }
    let mut wanted: Vec<(String, Value)> = vec![];
    for tok in toks.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
        let (name, spec) = match tok.split_once('[') {
            Some((n, s)) => (n.trim(), Some(s.trim_end_matches(']').trim())),
            None => (tok, None),
        };
        let key = name.to_lowercase();
        let r = resources
            .iter()
            .find(|r| r["id"] == name)
            .or_else(|| resources.iter().find(|r| lower(&r["id"]) == key || lower(&r["name"]) == key))
            .or_else(|| resources.iter().find(|r| r["aliases"].as_array().into_iter().flatten().any(|a| lower(a) == key)))
            .ok_or_else(|| {
                let known: Vec<&str> = resources.iter().take(12).filter_map(|r| r["id"].as_str()).collect();
                if known.is_empty() {
                    msg!("wasm.no_resource_none", name = name)
                } else {
                    msg!("wasm.no_resource", name = name, known = known.join(", "))
                }
            })?;
        let rid = r["id"].as_str().unwrap_or("").to_string();
        if wanted.iter().any(|(w, _)| *w == rid) {
            return Err(msg!("wasm.resource_twice", id = &rid));
        }
        let mut v = json!({});
        if let Some(s) = spec.filter(|s| !s.is_empty()) {
            let s = s.replace(',', ".").replace(' ', "");
            let num = |t: &str| t.parse::<f64>().ok().filter(|n| n.is_finite() && *n >= 0.0).ok_or_else(|| msg!("wasm.bad_resource_value", id = &rid, value = t));
            match r["type"].as_str().unwrap_or("work") {
                "material" => v["quantity"] = json!(num(&s)?),
                "cost" => v["amount"] = json!(num(&s)?),
                _ => match s.strip_suffix('%') {
                    Some(p) => {
                        num(p)?;
                        v["units"] = json!(s);
                    }
                    None => v["units"] = json!(num(&s)?),
                },
            }
        }
        wanted.push((rid, v));
    }
    let current: Vec<&Value> = doc["assignments"].as_array().into_iter().flatten().filter(|a| a["task"] == task).collect();
    let path = |r: &str| format!("/assignments/{}/{}", esc(task), esc(r));
    let mut out = vec![];
    for a in &current {
        let r = a["resource"].as_str().unwrap_or("");
        if !wanted.iter().any(|(w, _)| w == r) {
            out.push(op("remove", &path(r), None));
        }
    }
    for (rid, v) in wanted {
        match current.iter().find(|a| a["resource"] == rid.as_str()) {
            None => out.push(op("add", &path(&rid), Some(v))),
            Some(a) => {
                // The assignment's other fields are kept; only what is written in brackets changes.
                let mut keep = a.as_object().cloned().unwrap_or_default();
                for k in ["task", "resource", "units", "quantity", "amount"] {
                    keep.shift_remove(k);
                }
                let old: Map<String, Value> = a.as_object().cloned().unwrap_or_default().into_iter().filter(|(k, _)| k != "task" && k != "resource").collect();
                keep.extend(v.as_object().cloned().unwrap_or_default());
                if keep != old {
                    out.push(op("replace", &path(&rid), Some(Value::Object(keep))));
                }
            }
        }
    }
    Ok(out)
}

/// Assign to several tasks at once (the resource picker): `set` adds or changes those
/// assignments (`{resource, units | quantity | amount}`) and `remove` removes those of these resources. The
/// task's other assignments do not change.
pub fn assign_bulk(doc: &Value, tasks: &[&str], set: &[Value], remove: &[&str]) -> Result<Vec<Value>, Msg> {
    let items: Vec<&Value> = doc["items"].as_array().into_iter().flatten().collect();
    let resources: Vec<&Value> = doc["resources"].as_array().into_iter().flatten().collect();
    let assignments: Vec<&Value> = doc["assignments"].as_array().into_iter().flatten().collect();
    let mut out = vec![];
    for &task in tasks {
        if !items.iter().any(|x| x["id"] == task) {
            return Err(msg!("edit.not_found", id = task));
        }
        let path = |r: &str| format!("/assignments/{}/{}", esc(task), esc(r));
        let current = |r: &str| assignments.iter().find(|a| a["task"] == task && a["resource"] == r);
        for v in set {
            let rid = v["resource"].as_str().unwrap_or("");
            if !resources.iter().any(|r| r["id"] == rid) {
                return Err(msg!("wasm.no_resource_none", name = rid));
            }
            let mut val = v.as_object().cloned().unwrap_or_default();
            val.shift_remove("resource");
            match current(rid) {
                None => out.push(op("add", &path(rid), Some(Value::Object(val)))),
                Some(a) => {
                    let mut keep = a.as_object().cloned().unwrap_or_default();
                    for k in ["task", "resource", "units", "quantity", "amount"] {
                        keep.shift_remove(k);
                    }
                    let old: Map<String, Value> = a.as_object().cloned().unwrap_or_default().into_iter().filter(|(k, _)| k != "task" && k != "resource").collect();
                    keep.extend(val);
                    if keep != old {
                        out.push(op("replace", &path(rid), Some(Value::Object(keep))));
                    }
                }
            }
        }
        for &rid in remove {
            if current(rid).is_some() {
                out.push(op("remove", &path(rid), None));
            }
        }
    }
    Ok(out)
}

#[no_mangle]
pub extern "C" fn hitos_alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len);
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// # Safety
/// `ptr` and `cap` must come from `hitos_alloc`, `hitos_schedule` or `hitos_call` (`cap` = 4 + length).
#[no_mangle]
pub unsafe extern "C" fn hitos_free(ptr: *mut u8, cap: usize) {
    drop(Vec::from_raw_parts(ptr, 0, cap));
}

unsafe fn run(ptr: *const u8, len: usize, f: fn(&str) -> String) -> *mut u8 {
    let bytes = std::slice::from_raw_parts(ptr, len);
    let out = match std::str::from_utf8(bytes) {
        Ok(s) => f(s),
        Err(_) => json!({"ok": false, "diagnostics": [{
            "code": "HIT-S001", "severity": "error", "path": "", "message": Msg::new("wasm.not_utf8").render_with(DEFAULT_LANG, cat())
        }]})
        .to_string(),
    };
    let mut buf = Vec::with_capacity(out.len() + 4);
    buf.extend_from_slice(&(out.len() as u32).to_le_bytes());
    buf.extend_from_slice(out.as_bytes());
    let p = buf.as_mut_ptr();
    std::mem::forget(buf);
    p
}

/// # Safety
/// `ptr` must point to `len` valid bytes allocated with `hitos_alloc`.
#[no_mangle]
pub unsafe extern "C" fn hitos_schedule(ptr: *const u8, len: usize) -> *mut u8 {
    run(ptr, len, schedule_json)
}

/// # Safety
/// `ptr` must point to `len` valid bytes allocated with `hitos_alloc`.
#[no_mangle]
pub unsafe extern "C" fn hitos_call(ptr: *const u8, len: usize) -> *mut u8 {
    run(ptr, len, call_json)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> Value {
        json!({"hitos": "0.1", "project": {"start": "2027-01-04", "currency": "EUR"},
            "resources": [{"id": "ana", "name": "Ana", "rates": [{"hour": 50}]},
                          {"id": "hormigon", "name": "Hormigón", "type": "material", "rates": [{"perUnit": 10}]}],
            "items": [{"id": "F", "type": "summary", "name": "Fase"},
                      {"id": "T1", "type": "task", "name": "A", "duration": "P2D", "parent": "F"},
                      {"id": "T2", "type": "task", "name": "B", "duration": "P3D", "parent": "F"},
                      {"id": "T3", "type": "task", "name": "C", "duration": "P1D"}],
            "links": [{"from": "T1", "to": "T2", "type": "FS"}],
            "assignments": [{"task": "T1", "resource": "ana"}]})
    }

    fn call_v(req: Value) -> Value {
        serde_json::from_str(&call_json(&req.to_string())).unwrap()
    }

    #[test]
    fn import_mspdi_round_trip() {
        let x = call_v(json!({"fn": "export_mspdi", "document": plan(), "lang": "en"}));
        assert_eq!(x["ok"], true, "{x}");
        let r = call_v(json!({"fn": "import_mspdi", "xml": x["xml"], "lang": "en"}));
        assert_eq!(r["ok"], true, "{r}");
        let names: Vec<&str> = r["document"]["items"].as_array().unwrap().iter().filter_map(|i| i["name"].as_str()).collect();
        assert!(["Fase", "A", "B", "C"].iter().all(|n| names.contains(n)), "{names:?}");
        assert!(r["document"]["computed"]["inputHash"].is_string(), "the imported plan comes back scheduled");
        assert!(r["report"]["notes"].is_array());
        let bad = call_v(json!({"fn": "import_mspdi", "xml": "<html></html>", "lang": "en"}));
        assert_eq!(bad["ok"], false, "{bad}");
        let none = call_v(json!({"fn": "import_mspdi"}));
        assert_eq!(none["ok"], false);
    }

    #[test]
    fn revision_del_plan() {
        let r = call_v(json!({"fn": "review", "document": plan(), "lang": "de"}));
        assert_eq!(r["ok"], true, "{r}");
        let codes: Vec<&str> = r["findings"].as_array().unwrap().iter().map(|f| f["code"].as_str().unwrap()).collect();
        // By row: T2 (row 3) without resource; T3 (row 4) loose, without successor or predecessor and without resource.
        assert_eq!(codes, ["HIT-V020", "HIT-Q020", "HIT-Q021", "HIT-V020"], "{r}");
        assert_eq!(r["findings"][2]["item"], "T3");
        assert!(r["findings"][2]["message"].as_str().unwrap().contains("keinen Vorgänger"));
        assert_eq!(r["summary"]["byCategory"]["resources"], 2);
        let r = call_v(json!({"fn": "review", "document": plan(), "options": {"only": ["resources"], "min": "warning"}}));
        assert_eq!(r["findings"].as_array().unwrap().len(), 2);
        let r = call_v(json!({"fn": "review", "document": plan(), "options": {"min": "grave"}, "lang": "en"}));
        assert_eq!(r["ok"], false);
        assert_eq!(r["diagnostics"][0]["message"], "Invalid review option: min");
        let r = call_v(json!({"fn": "review", "document": {"hitos": "0.1"}}));
        assert_eq!(r["ok"], false);
    }

    #[test]
    fn calcula_y_rechaza() {
        let ok = schedule_json(r#"{"hitos":"0.1","project":{"start":"2027-01-04"},"items":[{"id":"A","type":"task","duration":"P1D"}]}"#);
        assert!(ok.contains(r#""ok":true"#));
        assert!(schedule_json("{").contains("HIT-S001"));
        assert!(call_json("{").contains("HIT-S001"));
        assert_eq!(call_v(json!({"fn": "nada"}))["ok"], false);
    }

    #[test]
    fn aplica_y_recalcula() {
        let r = call_v(json!({"fn": "apply", "document": plan(), "ops": [{"op": "replace", "path": "/items/T1/duration", "value": "P4D"}]}));
        assert_eq!(r["ok"], true);
        assert_eq!(r["document"]["computed"]["items"]["T2"]["start"], "2027-01-08T08:00");
        // 4 d × 8 h × 50 = 1600.
        assert_eq!(r["document"]["computed"]["cost"], 1600.0);
        // A cycle is not accepted and returns the reason.
        let r = call_v(json!({"fn": "apply", "document": plan(), "ops": [{"op": "add", "path": "/links/T2/T1"}]}));
        assert_eq!(r["ok"], false);
        assert!(!r["diagnostics"].as_array().unwrap().is_empty());
    }

    #[test]
    fn comparte_sin_costos() {
        let r = call_v(json!({"fn": "share", "document": plan()}));
        assert_eq!(r["ok"], true, "{r}");
        let d = &r["document"];
        assert!(d["resources"][0].get("rates").is_none() && d["computed"].get("cost").is_none() && d["project"].get("currency").is_none());
        assert_eq!(d["computed"]["inputHash"], json!(hitos_core::input_hash(d)));
        assert!(r["report"].as_array().unwrap().iter().any(|l| l.as_str().unwrap().starts_with("Quitado. Costos")));
        let r = call_v(json!({"fn": "share", "document": plan(), "without": ["recursos"]}));
        assert_eq!(r["document"]["resources"][0]["name"], "Recurso 1");
        assert!(r["document"]["computed"]["cost"].is_number());
        let r = call_v(json!({"fn": "share", "document": plan(), "without": ["sueldos"]}));
        assert_eq!(r["ok"], false);
        let r = call_v(json!({"fn": "share_categories"}));
        assert_eq!(r["categories"].as_array().unwrap().len(), hitos_core::share::CATEGORIES.len());
    }

    #[test]
    fn predecesoras_con_la_sintaxis_de_ms_project() {
        let r = call_v(json!({"fn": "edit", "action": "predecessors", "document": plan(), "task": "T3", "text": "T2FS+2d", "apply": true}));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["ops"][0]["path"], "/links/T2/T3");
        // T2 finishes on the 8th; two days of lag take T3 to Wednesday the 13th.
        assert_eq!(r["document"]["computed"]["items"]["T3"]["start"], "2027-01-13T08:00");
        let r = call_v(json!({"fn": "edit", "action": "predecessors", "document": plan(), "task": "T3", "text": "X9"}));
        assert_eq!(r["ok"], false);
    }

    #[test]
    fn lineas_base() {
        // The first stays active; overwriting it without a name keeps its old one; "only" touches only those tasks.
        let r = call_v(json!({"fn": "edit", "action": "baseline", "document": plan(), "baseline": "BL0", "name": "Contrato", "apply": true}));
        assert_eq!(r["ok"], true, "{r}");
        let d = r["document"].clone();
        assert_eq!(d["project"]["baseline"], "BL0");
        assert_eq!(d["baselines"][0]["items"]["T2"]["finish"], "2027-01-08T17:00");
        let mut d2 = d.clone();
        d2["items"][2]["duration"] = json!("P5D");
        let r = call_v(json!({"fn": "edit", "action": "baseline", "document": d2, "baseline": "BL0", "only": ["T3"], "apply": true}));
        assert_eq!(r["ops"][0]["op"], "replace", "{r}");
        assert_eq!(r["document"]["baselines"][0]["items"]["T2"]["finish"], "2027-01-08T17:00");
        let r = call_v(json!({"fn": "edit", "action": "baseline", "document": d2, "baseline": "BL0", "apply": true}));
        assert_eq!(r["document"]["baselines"][0]["name"], "Contrato");
        assert_eq!(r["document"]["baselines"][0]["items"]["T2"]["finish"], "2027-01-12T17:00");
        let r = call_v(json!({"fn": "edit", "action": "baseline", "document": r["document"], "baseline": "BL1", "apply": true}));
        assert_eq!(r["document"]["project"]["baseline"], "BL0");
        let r = call_v(json!({"fn": "edit", "action": "baseline_active", "document": r["document"], "baseline": "BL1", "apply": true}));
        assert_eq!(r["document"]["project"]["baseline"], "BL1");
        let r = call_v(json!({"fn": "edit", "action": "baseline_active", "document": plan(), "baseline": "BL7", "lang": "es"}));
        assert_eq!(r["ok"], false);
        assert!(r.to_string().contains("No existe la línea base BL7"), "{r}");
    }

    #[test]
    fn fechas_restante_y_restricciones() {
        // T1 (2 d) Mon 4–Tue 5; T2 (3 d) Wed 6–Fri 8; T3 (1 d) Mon 4.
        let r = call_v(json!({"fn": "edit", "action": "set_start", "document": plan(), "id": "T3", "text": "13/01/2027", "apply": true}));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["ops"][0]["value"], json!({"type": "SNET", "date": "2027-01-13"}));
        assert_eq!(r["document"]["computed"]["items"]["T3"]["start"], "2027-01-13T08:00");
        // T2 finish on Tuesday the 12th: Wed 6 to Tue 12 = 5 d.
        let r = call_v(json!({"fn": "edit", "action": "set_finish", "document": plan(), "id": "T2", "text": "12/01/27", "apply": true}));
        assert_eq!(r["ops"][0]["value"], "P5D", "{r}");
        assert_eq!(r["document"]["computed"]["items"]["T2"]["finish"], "2027-01-12T17:00");
        // Not started, remaining is the duration, with a note.
        let r = call_v(json!({"fn": "edit", "action": "remaining", "document": plan(), "id": "T2", "text": "+2d"}));
        assert_eq!(r["ops"][0]["path"], "/items/T2/duration");
        assert_eq!(r["ops"][0]["value"], "P5D");
        assert!(r["note"].is_string());
        let r = call_v(json!({"fn": "edit", "action": "duration", "document": plan(), "task": "T2", "text": "+1d"}));
        assert_eq!(r["value"], "P4D");
        let r = call_v(json!({"fn": "edit", "action": "constraint", "document": plan(), "id": "T3", "text": "MSO 11/01/2027", "apply": true}));
        assert_eq!(r["document"]["computed"]["items"]["T3"]["start"], "2027-01-11T08:00", "{r}");
        let mut d = plan();
        d["items"][3]["constraint"] = json!({"type": "MSO", "date": "2027-01-11"});
        let r = call_v(json!({"fn": "edit", "action": "set_start", "document": d, "id": "T3", "text": "2027-01-12"}));
        assert!(r["note"].as_str().unwrap().contains("MSO"));
        assert_eq!(call_v(json!({"fn": "edit", "action": "parse_date", "document": plan(), "text": "mié 10/03/27 14:00"}))["value"], "2027-03-10T14:00");
        assert_eq!(call_v(json!({"fn": "edit", "action": "set_start", "document": plan(), "id": "T3", "text": "30/02/2027"}))["ok"], false);
    }

    #[test]
    fn recursos_por_texto() {
        let ops = assign_text(&plan(), "T2", "ana[50%]; hormigón[12,5]").unwrap();
        assert_eq!(ops, vec![
            json!({"op": "add", "path": "/assignments/T2/ana", "value": {"units": "50%"}}),
            json!({"op": "add", "path": "/assignments/T2/hormigon", "value": {"quantity": 12.5}}),
        ]);
        assert_eq!(assign_text(&plan(), "T1", "").unwrap(), vec![json!({"op": "remove", "path": "/assignments/T1/ana"})]);
        assert!(assign_text(&plan(), "T1", "Ana").unwrap().is_empty());
        assert_eq!(assign_text(&plan(), "T1", "ana[2]").unwrap()[0]["op"], "replace");
        assert!(assign_text(&plan(), "T1", "pedro").unwrap_err().render_with(Lang::Es, cat()).contains("ana, hormigon"));
        // A summary also accepts resources (§7.9: they work its whole span).
        assert_eq!(assign_text(&plan(), "F", "ana[20%]").unwrap(), vec![json!({"op": "add", "path": "/assignments/F/ana", "value": {"units": "20%"}})]);
    }

    #[test]
    fn asignar_a_varias_tareas() {
        // T1 already has Ana: her units change; T2 gets her; removing someone not there does nothing.
        let ops = assign_bulk(&plan(), &["T1", "T2"], &[json!({"resource": "ana", "units": "20%"})], &["hormigon"]).unwrap();
        assert_eq!(ops, vec![
            json!({"op": "replace", "path": "/assignments/T1/ana", "value": {"units": "20%"}}),
            json!({"op": "add", "path": "/assignments/T2/ana", "value": {"units": "20%"}}),
        ]);
        assert_eq!(assign_bulk(&plan(), &["T1"], &[], &["ana"]).unwrap(), vec![json!({"op": "remove", "path": "/assignments/T1/ana"})]);
        assert!(assign_bulk(&plan(), &["T1"], &[json!({"resource": "pedro"})], &[]).is_err());
    }

    #[test]
    fn esquema_avance_e_ids() {
        let r = call_v(json!({"fn": "edit", "action": "indent", "document": plan(), "id": "T3", "apply": true}));
        assert_eq!(r["ok"], true, "{r}");
        assert!(r["document"]["items"].as_array().unwrap().iter().any(|x| x["id"] == "T3" && x["parent"] == "F"));
        let r = call_v(json!({"fn": "edit", "action": "outdent", "document": plan(), "id": "T2", "apply": true}));
        assert_eq!(r["ok"], true, "{r}");
        let r = call_v(json!({"fn": "edit", "action": "progress", "document": plan(), "id": "T1", "pct": 100}));
        assert_eq!(r["ops"].as_array().unwrap().len(), 3);
        let r = call_v(json!({"fn": "edit", "action": "update_through", "document": plan(), "status": "2027-01-06", "apply": true}));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["document"]["project"]["statusDate"], "2027-01-06");
        assert_eq!(call_v(json!({"fn": "edit", "action": "next_id", "document": plan(), "prefix": "T"}))["id"], "T4");
        let r = call_v(json!({"fn": "edit", "action": "duration", "text": "4h", "task": "T3"}));
        assert_eq!(r["value"], "PT4H");
        assert_eq!(r["ops"][0]["path"], "/items/T3/duration");
    }

    #[test]
    fn anade_debajo_de_la_seleccion() {
        let r = call_v(json!({"fn": "edit", "action": "add_item", "document": plan(), "after": "T1", "apply": true}));
        assert_eq!(r["id"], "T4");
        let ids: Vec<&str> = r["document"]["items"].as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["F", "T1", "T4", "T2", "T3"]);
        assert_eq!(r["document"]["items"][2]["parent"], "F");
        let r = call_v(json!({"fn": "edit", "action": "add_item", "document": plan(), "after": "F", "type": "milestone", "apply": true}));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["id"], "M1");
    }

    #[test]
    fn insertar_en_medio_conserva_las_relaciones() {
        let ids = |r: &Value| r["document"]["items"].as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        let row = |r: &Value, id: &str| r["document"]["computed"]["items"][id]["row"].as_u64().unwrap();
        // Under a summary, beside it: after everything it contains.
        let r = call_v(json!({"fn": "edit", "action": "add_item", "document": plan(), "below": "F", "apply": true}));
        assert_eq!(ids(&r), ["F", "T1", "T2", "T4", "T3"]);
        assert!(r["document"]["items"][3].get("parent").is_none());
        // Insert (before T2), inside F: T2 moves from row 3 to 4; the link is still T1 → T2.
        let r = call_v(json!({"fn": "edit", "action": "add_item", "document": plan(), "before": "T2", "name": "Nueva", "duration": "2d", "apply": true}));
        assert_eq!(ids(&r), ["F", "T1", "T4", "T2", "T3"]);
        assert_eq!(r["document"]["items"][2]["parent"], "F");
        assert_eq!(r["document"]["items"][2]["duration"], "P2D");
        assert_eq!((row(&r, "T4"), row(&r, "T2")), (3, 4));
        assert_eq!(r["document"]["links"], json!([{"from": "T1", "to": "T2", "type": "FS"}]));
        // Several pasted lines: consecutive ids, in order, unlinked.
        let r = call_v(json!({"fn": "edit", "action": "add_item", "document": plan(), "below": "T3",
            "items": [{"name": "Uno"}, {"name": "Dos", "duration": "3d"}, {"name": "Tres", "type": "milestone"}], "apply": true}));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["ids"], json!(["T4", "T5", "M1"]));
        assert_eq!(ids(&r), ["F", "T1", "T2", "T3", "T4", "T5", "M1"]);
        assert_eq!(r["document"]["links"].as_array().unwrap().len(), 1);
        // Empty plan: the first goes at the end.
        let empty = json!({"hitos": "0.1", "project": {"start": "2027-01-04"}, "items": []});
        let r = call_v(json!({"fn": "edit", "action": "add_item", "document": empty, "name": "Primera", "apply": true}));
        assert_eq!((r["id"].as_str(), row(&r, "T1")), (Some("T1"), 1));
    }

    #[test]
    fn vincular_y_desvincular_en_cadena() {
        // Row order, not selection order; summary F contains T1 and is skipped.
        let r = call_v(json!({"fn": "edit", "action": "chain", "document": plan(), "ids": ["T3", "T1", "T2", "F"], "apply": true}));
        assert_eq!(r["ok"], true, "{r}");
        let ls: Vec<String> = r["document"]["links"].as_array().unwrap().iter().map(|l| format!("{}>{}", l["from"].as_str().unwrap(), l["to"].as_str().unwrap())).collect();
        assert_eq!(ls, ["T1>T2", "T2>T3"]);
        assert_eq!(r["ops"].as_array().unwrap().len(), 1);
        let r = call_v(json!({"fn": "edit", "action": "unlink", "document": r["document"].clone(), "ids": ["T1", "T2"], "apply": true}));
        assert_eq!(r["document"]["links"].as_array().unwrap().len(), 1);
        assert!(call_v(json!({"fn": "edit", "action": "chain", "document": plan(), "ids": ["T1"]}))["ok"] == false);
    }

    #[test]
    fn calendarios_y_ausencias() {
        let mut p = plan();
        p["project"]["calendar"] = json!("lun-vie-8-17");
        p["calendars"] = json!([edit::calendar_preset("lun-vie-8-17").unwrap()]);
        let r = call_v(json!({"fn": "edit", "action": "new_calendar", "document": p, "name": "Turno corto", "apply": true}));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["id"], "turno-corto");
        let r = call_v(json!({"fn": "edit", "action": "calendar_week", "document": p, "calendar": "lun-vie-8-17", "day": "vie", "shifts": "8-14", "apply": true}));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["document"]["calendars"][0]["week"], json!({"5": ["08:00-14:00"]}));
        let r = call_v(json!({"fn": "edit", "action": "exception", "document": p, "calendar": "lun-vie-8-17", "date": "2027-01-05", "name": "Reyes", "apply": true}));
        assert_eq!(r["ok"], true, "{r}");
        let d = r["document"].clone();
        let r = call_v(json!({"fn": "edit", "action": "remove_exception", "document": d, "calendar": "lun-vie-8-17", "name": "reyes"}));
        assert_eq!(r["ops"][0]["op"], "remove");
        let ics = "BEGIN:VEVENT
DTSTART;VALUE=DATE:20270106
SUMMARY:Reyes
END:VEVENT";
        let r = call_v(json!({"fn": "edit", "action": "import_ics", "document": p, "calendar": "lun-vie-8-17", "text": ics, "apply": true}));
        assert_eq!(r["ok"], true, "{r}");
        let r = call_v(json!({"fn": "edit", "action": "absence", "document": p, "resource": "ana", "from": "2027-01-05", "apply": true}));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["document"]["resources"][0]["calendar"], "res-ana");
        let r = call_v(json!({"fn": "edit", "action": "availability", "document": p, "resource": "ana", "from": "2027-01-11", "units": "50%"}));
        assert_eq!(r["ops"][0]["value"], json!([{"from": "2027-01-11", "units": "50%"}]));
        let r = call_v(json!({"fn": "edit", "action": "availability", "document": p, "resource": "ana", "periods": [{"to": "2027-01-08", "units": 0}], "apply": true}));
        assert_eq!(r["ok"], true, "{r}");
    }

    #[test]
    fn catalogo_completo() {
        let errors = hitos_core::i18n::check_tables(&[hitos_core::i18n::core_tables(), &[catalog::T]].concat());
        assert!(errors.is_empty(), "{}", errors.join("\n"));
        let missing = hitos_core::i18n::missing_keys_in_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src"), cat());
        assert!(missing.is_empty(), "{}", missing.join("\n"));
    }

    #[test]
    fn textos_en_el_idioma_de_la_peticion() {
        let msg = |r: &Value| r["diagnostics"][0]["message"].as_str().unwrap_or("").to_string();
        // Without `lang`, Spanish (compatibility); with `lang`, English or German.
        let bad = json!({"fn": "edit", "action": "set_start", "document": plan(), "id": "T3", "text": "30/02/2027"});
        assert!(msg(&call_v(bad.clone())).starts_with("Fecha inválida"), "{}", msg(&call_v(bad.clone())));
        let mut en = bad.clone();
        en["lang"] = json!("en");
        assert!(msg(&call_v(en)).starts_with("Invalid date"));
        let mut de = bad.clone();
        de["lang"] = json!("de-DE");
        assert!(msg(&call_v(de)).starts_with("Ungültiges Datum"));
        // Engine diagnostics.
        let r = call_v(json!({"fn": "schedule", "lang": "de", "document": {"hitos": "0.1", "project": {"start": "2027-01-04"},
            "items": [{"id": "A", "type": "task"}]}}));
        assert_eq!(r["ok"], false);
        assert_eq!(msg(&r), "Vorgang A hat keine Dauer");
        assert_eq!(r["diagnostics"][0]["code"], "HIT-E008");
        // Notes, share report and categories.
        let mut d = plan();
        d["items"][3]["constraint"] = json!({"type": "MSO", "date": "2027-01-11"});
        let r = call_v(json!({"fn": "edit", "action": "set_start", "lang": "en", "document": d, "id": "T3", "text": "2027-01-12"}));
        assert_eq!(r["note"], "Constraint MSO 2027-01-11 is replaced by SNET 2027-01-12");
        let r = call_v(json!({"fn": "share", "lang": "de", "document": plan(), "without": ["recursos"]}));
        assert_eq!(r["document"]["resources"][0]["name"], "Ressource 1");
        assert!(r["report"].as_array().unwrap().iter().any(|l| l.as_str().unwrap().starts_with("Entfernt. Ressourcennamen")), "{r}");
        let r = call_v(json!({"fn": "share", "lang": "en", "document": plan(), "without": ["costs"]}));
        assert_eq!(r["ok"], true, "{r}");
        let r = call_v(json!({"fn": "share_categories", "lang": "en"}));
        assert_eq!(r["categories"][0]["name"], "costs");
        assert_eq!(r["categories"][0]["label"], "Costs, rates and currency");
        // Default names and dates: en-US puts the month first.
        let r = call_v(json!({"fn": "edit", "action": "add_item", "lang": "de", "document": plan(), "apply": true}));
        assert_eq!(r["document"]["items"][4]["name"], "Neuer Vorgang");
        assert_eq!(call_v(json!({"fn": "edit", "action": "parse_date", "lang": "en-US", "text": "03/10/2027"}))["value"], "2027-03-10");
        assert_eq!(call_v(json!({"fn": "edit", "action": "parse_date", "lang": "en", "text": "03/10/2027"}))["value"], "2027-10-03");
        assert_eq!(call_v(json!({"fn": "edit", "action": "parse_date", "lang": "de", "text": "10. März 2027"}))["value"], "2027-03-10");
        let r = call_v(json!({"fn": "nada", "lang": "en"}));
        assert_eq!(msg(&r), "Unknown function: \"nada\"");
    }

    #[test]
    fn abi_ida_y_vuelta() {
        let s = br#"{"hitos":"0.1","project":{"start":"2027-01-04"},"items":[]}"#;
        let c = br#"{"fn":"edit","action":"next_id","document":{"items":[]}}"#;
        unsafe {
            for (input, f) in [(&s[..], hitos_schedule as unsafe extern "C" fn(*const u8, usize) -> *mut u8), (&c[..], hitos_call)] {
                let p = hitos_alloc(input.len());
                std::ptr::copy_nonoverlapping(input.as_ptr(), p, input.len());
                let r = f(p, input.len());
                let n = u32::from_le_bytes(std::slice::from_raw_parts(r, 4).try_into().unwrap()) as usize;
                let out = std::str::from_utf8(std::slice::from_raw_parts(r.add(4), n)).unwrap();
                assert!(out.contains(r#""ok":true"#), "{out}");
                hitos_free(r, n + 4);
                hitos_free(p, input.len());
            }
        }
    }
}
