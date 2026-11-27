// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Link requests (§5.5). When a task of mine becomes a predecessor of one in another plan,
//! its owner gets a request in `<their file>.requests` and decides: accepting adds to their plan the
//! reference to mine and the link, and their task follows mine; rejecting changes nothing and is not
//! asked again. Another's `.hitos` is never written.

use crate::cmd_refs::{read_plan, relative, source_path};
use crate::lang::tr_in;
use hitos_core::edit::{reference_add, reference_name};
use hitos_core::ops::{esc, op};
use hitos_core::reference::{cross_cycle, outgoing, view};
use hitos_core::{msg, Lang};
use serde_json::{json, Value};
use std::path::PathBuf;

pub fn path(file: &str) -> PathBuf {
    PathBuf::from(format!("{file}.requests"))
}

pub fn read(file: &str) -> Vec<Value> {
    std::fs::read_to_string(path(file)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v.as_array().cloned()).unwrap_or_default()
}

fn write(file: &str, list: &[Value]) -> std::io::Result<()> {
    crate::write_atomic(path(file), serde_json::to_string_pretty(&json!(list)).unwrap() + "\n")
}

fn now() -> String {
    hitos_runtime::iso(hitos_runtime::now_secs())
}

fn new_id() -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    format!("{:016x}", (t ^ ((std::process::id() as u128) << 40)) as u64)
}

/// The same request: same requesting plan, same two tasks and same type.
fn same(e: &Value, project: &Value, from: &str, to: &str, kind: &str) -> bool {
    e["from"]["project"] == *project && e["link"]["from"] == from && e["link"]["to"] == to && e["link"]["type"].as_str().unwrap_or("FS") == kind
}

/// From the requesting plan (`file`): one request per link mine → theirs that does not have one yet;
/// those no longer linked are withdrawn (pending) or marked as removed (accepted).
/// Returns warnings for what could not be written.
pub fn sync_outgoing(file: &str, doc: &Value, me: &str, l: Lang) -> Vec<String> {
    let mine = &doc["project"]["id"];
    let outs = outgoing(doc);
    let mut warn = vec![];
    // Files of the other plans: those of current links and those of all references (to withdraw).
    let mut targets: Vec<String> = doc["references"].as_array().into_iter().flatten().filter_map(|r| r["source"].as_str().map(String::from)).collect();
    targets.dedup();
    for src in targets {
        let target = source_path(file, &src);
        let tfile = target.display().to_string();
        if !target.is_file() {
            continue;
        }
        let mut list = read(&tfile);
        let before = list.clone();
        let here: Vec<&Value> = outs.iter().filter(|o| o["source"] == src.as_str() && o["item"].is_string()).collect();
        for o in &here {
            let (from, to, kind) = (o["from"].as_str().unwrap_or(""), o["item"].as_str().unwrap_or(""), o["type"].as_str().unwrap_or("FS"));
            match list.iter_mut().find(|e| same(e, mine, from, to, kind)) {
                // Withdrawn before and back now: asked again. Rejected: not asked again.
                Some(e) if e["state"] == "withdrawn" => {
                    e["state"] = json!("pending");
                    e["createdAt"] = json!(now());
                }
                Some(e) if e["removed"] == true => {
                    e.as_object_mut().map(|x| {
                        x.shift_remove("removed");
                        x.shift_remove("acknowledged")
                    });
                }
                Some(_) => {}
                None => list.push(json!({
                    "id": new_id(),
                    "from": {"project": mine, "name": doc["project"]["name"], "owner": doc["project"]["owner"].as_str().unwrap_or(me),
                             "source": relative(&tfile, file)},
                    "link": {"from": from, "fromName": o["fromName"], "key": o["key"], "to": to, "type": kind, "lag": o["lag"]},
                    "createdAt": now(), "state": "pending"})),
            }
        }
        for e in list.iter_mut().filter(|e| e["from"]["project"] == *mine) {
            let alive = here.iter().any(|o| same(e, mine, o["from"].as_str().unwrap_or(""), o["item"].as_str().unwrap_or(""), o["type"].as_str().unwrap_or("FS")));
            if alive {
                continue;
            }
            if e["state"] == "pending" {
                e["state"] = json!("withdrawn");
            } else if e["state"] == "accepted" && e["removed"] != true {
                e["removed"] = json!(true);
            }
        }
        if list != before {
            if let Err(err) = write(&tfile, &list) {
                warn.push(tr_in(l, &msg!("cli.rq.not_sent", path = path(&tfile).display(), error = err)));
            }
        }
    }
    warn
}

/// State of each link mine → theirs, read from the other plans' `.requests`:
/// `{"T1->montaje:X": "pending" | "accepted" | "rejected"}`.
pub fn outgoing_states(file: &str, doc: &Value) -> Value {
    let mut m = serde_json::Map::new();
    for o in outgoing(doc) {
        let (Some(src), Some(to)) = (o["source"].as_str(), o["item"].as_str()) else { continue };
        let tfile = source_path(file, src).display().to_string();
        let from = o["from"].as_str().unwrap_or("");
        let state = read(&tfile).into_iter().find(|e| same(e, &doc["project"]["id"], from, to, o["type"].as_str().unwrap_or("FS")))
            .map_or(Value::Null, |e| e["state"].clone());
        m.insert(format!("{from}->{}:{to}", o["ref"].as_str().unwrap_or("")), state);
    }
    Value::Object(m)
}

/// What the owner of `file` has to decide: pending requests and accepted links the other removed.
pub fn incoming(file: &str, doc: &Value) -> Vec<Value> {
    read(file)
        .into_iter()
        .filter(|e| e["state"] == "pending" || (e["state"] == "accepted" && e["removed"] == true && e["acknowledged"] != true))
        .map(|mut e| {
            let to = e["link"]["to"].as_str().unwrap_or("").to_string();
            let name = doc["items"].as_array().into_iter().flatten().find(|i| i["id"] == to.as_str()).and_then(|i| i["name"].as_str()).unwrap_or(&to).to_string();
            e["link"]["toName"] = json!(name);
            e
        })
        .collect()
}

/// Answer of the owner of `file`: `accept`, `reject`, and for a link the other removed, `unlink`
/// (also remove mine) or `keep`. Returns the operations for their plan (empty if unchanged), the
/// label and the answered request list, which the caller saves with `save` once the change is applied.
pub fn answer(file: &str, doc: &Value, id: &str, action: &str, by: &str, l: Lang) -> Result<(Vec<Value>, String, Vec<Value>), String> {
    let t = |m: hitos_core::Msg| tr_in(l, &m);
    let mut list = read(file);
    let e = list.iter_mut().find(|e| e["id"] == id).ok_or_else(|| t(msg!("cli.rq.unknown", id = id)))?;
    let who = e["from"]["name"].as_str().unwrap_or("?").to_string();
    let (from, key, to) = (e["link"]["from"].as_str().unwrap_or("").to_string(), e["link"]["key"].clone(), e["link"]["to"].as_str().unwrap_or("").to_string());
    let alias_of = |doc: &Value| doc["references"].as_array().into_iter().flatten().find(|r| r["project"] == e["from"]["project"]).and_then(|r| r["id"].as_str()).map(String::from);
    let (ops, label) = match action {
        "accept" => {
            let other_path = source_path(file, e["from"]["source"].as_str().unwrap_or(""));
            let other = read_plan(&other_path).map_err(|err| t(msg!("cli.ref.cannot_read", path = other_path.display(), error = err)))?;
            if let Some(chain) = cross_cycle(doc, &other, &from, &to) {
                return Err(format!("[HIT-M028] {}", t(msg!("ref.cycle", chain = chain.join(" → ")))));
            }
            let mut ops = vec![];
            let alias = match alias_of(doc) {
                Some(a) => a,
                None => {
                    let a = reference_name(doc, other["project"]["name"].as_str().unwrap_or(&who));
                    let mut cache = view(&other).map_err(|_| t(msg!("cli.ref.invalid_plan", path = other_path.display())))?;
                    cache["readAt"] = json!(now());
                    let src = relative(file, &other_path.display().to_string());
                    ops.extend(reference_add(doc, &a, other["project"]["id"].as_str().unwrap_or(""), &src, Some(cache), false).map_err(|m| t(m))?);
                    a
                }
            };
            let pred = key.as_str().map_or_else(|| format!("{alias}:{from}"), |k| format!("{alias}#{k}"));
            let mut v = json!({"type": e["link"]["type"].as_str().unwrap_or("FS")});
            if e["link"]["lag"].is_string() {
                v["lag"] = e["link"]["lag"].clone();
            }
            ops.push(op("add", &format!("/links/{}/{}", esc(&pred), esc(&to)), Some(v)));
            (ops, t(msg!("cli.rq.accepted", plan = &who, a = e["link"]["fromName"].as_str().unwrap_or(&from), b = &to)))
        }
        "reject" => (vec![], t(msg!("cli.rq.rejected", plan = &who, b = &to))),
        "unlink" => {
            let alias = alias_of(doc).unwrap_or_default();
            let mine: Vec<Value> = doc["links"].as_array().into_iter().flatten()
                .filter(|lk| lk["to"] == to.as_str() && lk["from"].as_str().is_some_and(|f| key.as_str().is_some_and(|k| f == format!("{alias}#{k}")) || f == format!("{alias}:{from}")))
                .map(|lk| op("remove", &format!("/links/{}/{}", esc(lk["from"].as_str().unwrap_or("")), esc(&to)), None))
                .collect();
            (mine, t(msg!("cli.rq.unlinked", plan = &who, b = &to)))
        }
        "keep" => (vec![], t(msg!("cli.rq.kept", plan = &who, b = &to))),
        _ => return Err(t(msg!("cli.rq.unknown_action", action = action))),
    };
    // The state is saved even if the plan does not change (reject, keep).
    match action {
        "accept" => e["state"] = json!("accepted"),
        "reject" => e["state"] = json!("rejected"),
        _ => e["acknowledged"] = json!(true),
    }
    e["answeredAt"] = json!(now());
    e["answeredBy"] = json!(by);
    Ok((ops, label, list))
}

/// Saves the answered requests.
pub fn save(file: &str, list: &[Value]) -> std::io::Result<()> {
    write(file, list)
}
