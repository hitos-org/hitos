// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Transactions: lists of ID-addressed operations that change a plan atomically.
//! Every change goes through here (commands, viewer and agents), and is accepted only if the resulting plan is valid.
//!
//! Paths (a segment containing `/` or `~` is written `~1` or `~0`, as in JSON Pointer):
//!   /project/<field>…
//!   /items/-            /items/<id>          /items/<id>/<field>…
//!   /links/<from>/<to>                       /links/<from>/<to>/<field>
//!   /assignments/<task>/<resource>           /assignments/<task>/<resource>/<field>
//!   /resources|calendars|triggers|baselines|views/-   …/<id>   …/<id>/<field>…
//! Operations: `add`, `remove`, `replace` and `move` (items only: `after`, `before`, `parent`).

use crate::i18n::Msg;
use crate::model::{parse_plan, Diagnostic};
use crate::msg;
use serde_json::{json, Map, Value};

fn fail(path: &str, m: Msg) -> Vec<Diagnostic> {
    vec![Diagnostic::error("HIT-P001", path, m)]
}

fn segs(path: &str) -> Vec<String> {
    path.trim_start_matches('/').split('/').map(|s| s.replace("~1", "/").replace("~0", "~")).collect()
}

/// Collections keyed by `id`.
const KEYED: [&str; 7] = ["items", "resources", "calendars", "triggers", "baselines", "views", "references"];

/// Field that identifies each member of a collection.
fn key_field(_c: &str) -> &'static str {
    "id"
}

fn array<'a>(doc: &'a mut Value, name: &str) -> &'a mut Vec<Value> {
    let o = doc.as_object_mut().expect("documento");
    let v = o.entry(name).or_insert_with(|| json!([]));
    if !v.is_array() {
        *v = json!([]);
    }
    v.as_array_mut().unwrap()
}

/// Changes a nested field inside an object: `add`/`replace` set it, `remove` removes it.
fn set_field(target: &mut Value, rest: &[String], op: &str, value: Option<&Value>, path: &str) -> Result<(), Vec<Diagnostic>> {
    let (last, parents) = rest.split_last().ok_or_else(|| fail(path, msg!("ops.incomplete_path")))?;
    let mut cur = target;
    for k in parents {
        if !cur.get(k).is_some_and(Value::is_object) {
            if op == "remove" {
                return Err(fail(path, msg!("ops.not_found", what = k)));
            }
            cur[k.as_str()] = json!({});
        }
        cur = cur.get_mut(k).unwrap();
    }
    let o = cur.as_object_mut().ok_or_else(|| fail(path, msg!("ops.target_not_object")))?;
    if last == "id" {
        return Err(fail(path, msg!("ops.id_permanent")));
    }
    match op {
        "remove" => {
            o.shift_remove(last.as_str()).ok_or_else(|| fail(path, msg!("ops.not_found", what = last)))?;
        }
        _ => {
            o.insert(last.clone(), value.cloned().ok_or_else(|| fail(path, msg!("ops.missing_value")))?);
        }
    }
    Ok(())
}

/// Position of an item at the end of its subtree, to insert "after" without splitting a summary task.
fn subtree_end(items: &[Value], idx: usize) -> usize {
    let id = items[idx]["id"].as_str().unwrap_or("").to_string();
    let mut inside = vec![id];
    let mut end = idx;
    for (k, it) in items.iter().enumerate().skip(idx + 1) {
        match it["parent"].as_str() {
            Some(p) if inside.iter().any(|x| x == p) => {
                inside.push(it["id"].as_str().unwrap_or("").to_string());
                end = k;
            }
            _ => break,
        }
    }
    end
}

fn place(items: &mut Vec<Value>, mut it: Value, op: &Value, path: &str) -> Result<(), Vec<Diagnostic>> {
    if let Some(p) = op.get("parent") {
        if p.is_null() {
            it.as_object_mut().unwrap().shift_remove("parent");
        } else {
            it["parent"] = p.clone();
        }
    }
    let pos = |k: &str| -> Result<Option<usize>, Vec<Diagnostic>> {
        match op.get(k).and_then(Value::as_str) {
            None => Ok(None),
            Some(id) => items.iter().position(|x| x["id"] == id).map(Some).ok_or_else(|| fail(path, msg!("ops.not_found", what = id))),
        }
    };
    let at = match (pos("after")?, pos("before")?) {
        (Some(i), _) => subtree_end(items, i) + 1,
        (None, Some(i)) => i,
        // No position: at the end of its summary task, or at the end of the plan.
        (None, None) => match it["parent"].as_str().and_then(|p| items.iter().position(|x| x["id"] == p)) {
            Some(i) => subtree_end(items, i) + 1,
            None => items.len(),
        },
    };
    items.insert(at.min(items.len()), it);
    Ok(())
}

fn apply_one(doc: &mut Value, op: &Value) -> Result<(), Vec<Diagnostic>> {
    let kind = op["op"].as_str().unwrap_or("");
    let path = op["path"].as_str().unwrap_or("");
    let s = segs(path);
    let value = op.get("value");
    if !["add", "remove", "replace", "move"].contains(&kind) {
        return Err(fail(path, msg!("ops.unknown_op", op = format!("{kind:?}"))));
    }
    match s.first().map(String::as_str) {
        Some("project") => {
            let p = doc.as_object_mut().unwrap().entry("project").or_insert_with(|| json!({}));
            set_field(p, &s[1..], kind, value, path)
        }
        Some(c @ ("links" | "assignments")) if s.len() >= 3 => {
            let (ka, kb) = if c == "links" { ("from", "to") } else { ("task", "resource") };
            let list = array(doc, c);
            let found = list.iter().position(|x| x[ka] == s[1].as_str() && x[kb] == s[2].as_str());
            match (kind, s.len(), found) {
                ("add", 3, None) => {
                    let mut v = value.cloned().unwrap_or_else(|| json!({}));
                    if !v.is_object() {
                        return Err(fail(path, msg!("ops.value_not_object")));
                    }
                    v[ka] = json!(s[1]);
                    v[kb] = json!(s[2]);
                    list.push(v);
                    Ok(())
                }
                ("add", 3, Some(_)) => Err(fail(path, msg!("ops.already_exists_here"))),
                ("remove", 3, Some(i)) => {
                    list.remove(i);
                    Ok(())
                }
                ("replace", 3, Some(i)) => {
                    let mut v = value.cloned().ok_or_else(|| fail(path, msg!("ops.missing_value")))?;
                    v[ka] = json!(s[1]);
                    v[kb] = json!(s[2]);
                    list[i] = v;
                    Ok(())
                }
                (_, n, Some(i)) if n > 3 => set_field(&mut list[i], &s[3..], kind, value, path),
                _ => Err(fail(path, msg!("ops.not_found_here"))),
            }
        }
        // Replace a whole collection (e.g. all baselines at once).
        Some(c) if s.len() == 1 && kind == "replace" && (KEYED.contains(&c) || ["links", "assignments", "extensions"].contains(&c)) => {
            let v = value.cloned().ok_or_else(|| fail(path, msg!("ops.missing_value")))?;
            doc.as_object_mut().unwrap().insert(c.to_string(), v);
            Ok(())
        }
        Some(c) if KEYED.contains(&c) && s.len() >= 2 => {
            let kf = key_field(c);
            let list = array(doc, c);
            if s[1] == "-" {
                if kind != "add" {
                    return Err(fail(path, msg!("ops.dash_only_add")));
                }
                let v = value.cloned().ok_or_else(|| fail(path, msg!("ops.missing_value")))?;
                let id = v[kf].as_str().ok_or_else(|| fail(path, msg!("ops.new_needs_id")))?;
                if list.iter().any(|x| x[kf] == id) {
                    return Err(fail(path, msg!("ops.already_exists", what = id)));
                }
                return if c == "items" { place(list, v, op, path) } else { list.push(v); Ok(()) };
            }
            let i = list.iter().position(|x| x[kf] == s[1].as_str()).ok_or_else(|| fail(path, msg!("ops.not_found", what = &s[1])))?;
            match (kind, s.len()) {
                ("remove", 2) => {
                    let removed = list.remove(i);
                    if c == "items" {
                        remove_item_refs(doc, &removed, op["cascade"].as_bool().unwrap_or(false), path)?;
                    }
                    Ok(())
                }
                ("replace", 2) => {
                    let mut v = value.cloned().ok_or_else(|| fail(path, msg!("ops.missing_value")))?;
                    v[kf] = json!(s[1]);
                    list[i] = v;
                    Ok(())
                }
                ("move", 2) if c == "items" => {
                    let it = list.remove(i);
                    place(list, it, op, path)
                }
                (_, n) if n > 2 => set_field(&mut list[i], &s[2..], kind, value, path),
                _ => Err(fail(path, msg!("ops.invalid_for_path"))),
            }
        }
        _ => Err(fail(path, msg!("ops.unknown_path"))),
    }
}

/// Removing an item removes its links and assignments; a summary task requires `cascade` to remove its children.
fn remove_item_refs(doc: &mut Value, removed: &Value, cascade: bool, path: &str) -> Result<(), Vec<Diagnostic>> {
    let id = removed["id"].as_str().unwrap_or("").to_string();
    let mut gone = vec![id.clone()];
    loop {
        let kids: Vec<String> = array(doc, "items")
            .iter()
            .filter(|x| x["parent"].as_str().is_some_and(|p| gone.iter().any(|g| g == p)))
            .filter_map(|x| x["id"].as_str().map(String::from))
            .filter(|k| !gone.contains(k))
            .collect();
        if kids.is_empty() {
            break;
        }
        if !cascade {
            return Err(fail(path, msg!("ops.has_children", id = id)));
        }
        gone.extend(kids);
    }
    array(doc, "items").retain(|x| !gone.iter().any(|g| x["id"] == g.as_str()));
    array(doc, "links").retain(|l| !gone.iter().any(|g| l["from"] == g.as_str() || l["to"] == g.as_str()));
    array(doc, "assignments").retain(|a| !gone.iter().any(|g| a["task"] == g.as_str()));
    Ok(())
}

/// Applies a transaction. Returns the new document (without `computed`) or the errors; on failure, nothing changes.
pub fn apply(doc: &Value, ops: &[Value]) -> Result<Value, Vec<Diagnostic>> {
    apply_scheduled(doc, ops).map(|(mut d, _)| {
        d.as_object_mut().unwrap().shift_remove("computed");
        d
    })
}

/// Like `apply`, but returns the already scheduled plan (with `computed`) and its diagnostics:
/// validation already requires scheduling it, so there is no need to do it twice.
pub fn apply_scheduled(doc: &Value, ops: &[Value]) -> Result<(Value, Vec<Diagnostic>), Vec<Diagnostic>> {
    apply_schedule(doc, ops).map(|(v, d, _)| (v, d))
}

/// `apply_scheduled` that also returns the schedule, for callers that need it afterwards (events, warnings).
/// With references to other plans (§5.5) there is no single schedule to return: `None`.
pub fn apply_schedule(doc: &Value, ops: &[Value]) -> Result<(Value, Vec<Diagnostic>, Option<crate::schedule::Schedule>), Vec<Diagnostic>> {
    let mut out = doc.clone();
    if !out.is_object() {
        return Err(fail("", msg!("diag.not_object")));
    }
    out.as_object_mut().unwrap().shift_remove("computed");
    for (n, op) in ops.iter().enumerate() {
        apply_one(&mut out, op).map_err(|d| d.into_iter().map(|x| x.within(msg!("ops.operation_n", n = n + 1))).collect::<Vec<_>>())?;
    }
    // Empty lists created by the transaction add nothing to the file.
    let o = out.as_object_mut().unwrap();
    for k in ["links", "assignments", "resources", "triggers", "baselines", "views", "references"] {
        if o.get(k).and_then(Value::as_array).is_some_and(Vec::is_empty) && doc.get(k).is_none() {
            o.shift_remove(k);
        }
    }
    if crate::reference::uses_references(&out) {
        return with_references(doc, out).map(|(v, d)| (v, d, None));
    }
    let (plan, mut diags) = parse_plan(&out);
    let errors: Vec<Diagnostic> = diags.iter().filter(|d| d.is_error()).cloned().collect();
    if !errors.is_empty() {
        return Err(errors);
    }
    // Cycles only show up when sorting the graph: a plan that cannot be scheduled is not saved.
    let s = crate::schedule::schedule(plan.expect("plan sin errores"), crate::schedule::Options::default())?;
    let computed = s.to_computed(&out);
    diags.extend(s.diagnostics.iter().cloned());
    out.as_object_mut().unwrap().insert("computed".into(), computed);
    Ok((out, diags, Some(s)))
}

/// A plan with references is validated with its cache. Rejected: whatever prevents scheduling, and links or
/// keys the transaction leaves broken (`HIT-M021`, `HIT-M022`); what was already wrong does not block other changes.
fn with_references(before: &Value, out: Value) -> Result<(Value, Vec<Diagnostic>), Vec<Diagnostic>> {
    let opt = crate::schedule::Options::default();
    let (res, diags) = crate::reference::schedule_with(&out, &Default::default(), opt)?;
    let bad = |d: &Diagnostic| matches!(d.code, "HIT-M021" | "HIT-M022");
    let old: Vec<(String, String)> = match crate::reference::schedule_with(before, &Default::default(), opt) {
        Ok((_, d)) => d.iter().filter(|x| bad(x)).map(|x| (x.code.to_string(), x.msg.render(crate::Lang::En))).collect(),
        Err(_) => vec![],
    };
    let new: Vec<Diagnostic> = diags.iter().filter(|x| bad(x) && !old.contains(&(x.code.to_string(), x.msg.render(crate::Lang::En)))).cloned().collect();
    if !new.is_empty() {
        return Err(new);
    }
    Ok((res, diags))
}

/// Operations from JSON: a list, or an object with `ops`.
pub fn parse_ops(v: &Value) -> Result<Vec<Value>, Msg> {
    let list = v.as_array().or_else(|| v.get("ops").and_then(Value::as_array)).ok_or_else(|| msg!("ops.expected_list"))?;
    Ok(list.clone())
}

pub fn op(kind: &str, path: &str, value: Option<Value>) -> Value {
    let mut m = Map::new();
    m.insert("op".into(), json!(kind));
    m.insert("path".into(), json!(path));
    if let Some(v) = value {
        m.insert("value".into(), v);
    }
    Value::Object(m)
}

/// Escapes a path segment.
pub fn esc(s: &str) -> String {
    s.replace('~', "~0").replace('/', "~1")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Value {
        json!({"hitos": "0.1", "project": {"start": "2027-01-04"},
            "items": [{"id": "F", "type": "summary", "name": "Fase"}, {"id": "A", "type": "task", "duration": "P1D", "parent": "F"},
                      {"id": "B", "type": "task", "duration": "P2D"}],
            "links": [{"from": "A", "to": "B", "type": "FS"}]})
    }

    #[test]
    fn anade_en_su_resumen_y_cambia_campos() {
        let d = apply(&base(), &[
            json!({"op": "add", "path": "/items/-", "value": {"id": "C", "type": "task", "duration": "P1D", "parent": "F"}}),
            json!({"op": "replace", "path": "/items/B/duration", "value": "P5D"}),
            json!({"op": "add", "path": "/links/C/B", "value": {"type": "SS", "lag": "P1D"}}),
            json!({"op": "replace", "path": "/project/name", "value": "Obra"}),
        ]).unwrap();
        let ids: Vec<&str> = d["items"].as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["F", "A", "C", "B"]);
        assert_eq!(d["items"][3]["duration"], "P5D");
        assert_eq!(d["links"][1], json!({"type": "SS", "lag": "P1D", "from": "C", "to": "B"}));
        assert_eq!(d["project"]["name"], "Obra");
    }

    #[test]
    fn atomica_y_validada() {
        // The second operation creates a cycle: nothing changes.
        let r = apply(&base(), &[json!({"op": "replace", "path": "/items/B/duration", "value": "P9D"}),
                                 json!({"op": "add", "path": "/links/B/A"})]);
        assert!(r.is_err());
        assert!(apply(&base(), &[json!({"op": "replace", "path": "/items/A/id", "value": "X"})]).is_err());
    }

    #[test]
    fn quitar_resumen_requiere_cascade_y_limpia_relaciones() {
        assert!(apply(&base(), &[json!({"op": "remove", "path": "/items/F"})]).is_err());
        let d = apply(&base(), &[json!({"op": "remove", "path": "/items/F", "cascade": true})]).unwrap();
        assert_eq!(d["items"].as_array().unwrap().len(), 1);
        assert!(d.get("links").is_none_or(|l| l.as_array().unwrap().is_empty()));
    }

    #[test]
    fn mover_debajo_de_otro() {
        let d = apply(&base(), &[json!({"op": "move", "path": "/items/B", "parent": "F", "after": "A"})]).unwrap();
        assert_eq!(d["items"][2]["parent"], "F");
    }
}
