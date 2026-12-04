// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Programs, insertion and portfolios end to end with the `conformance/programa-*`, `insertar-*` and `cartera-*` cases.
//! Each case stores in `input` the document that must result; the general suite computes its dates.

use hitos_core::program::{combine, insert};
use hitos_core::{ops, schedule_document, Options};
use serde_json::Value;
use std::fs;

fn cases(prefix: &str) -> Vec<(String, Value)> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../conformance");
    let mut v: Vec<(String, Value)> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with(prefix) && p.extension().is_some_and(|x| x == "json"))
        .map(|p| (p.display().to_string(), serde_json::from_str(&fs::read_to_string(&p).unwrap()).unwrap()))
        .collect();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

fn check_dates(name: &str, doc: &Value, case: &Value, errors: &mut Vec<String>) {
    let (out, _) = match schedule_document(doc, Options::default()) {
        Ok(x) => x,
        Err(d) => return errors.push(format!("{name}: {d:?}")),
    };
    for (id, e) in case["expected"].as_object().unwrap() {
        let c = &out["computed"]["items"][id];
        if c["start"] != e[0] || c["finish"] != e[1] || (!e[2].is_null() && c["totalSlackMinutes"] != e[2]) {
            errors.push(format!("{name}/{id}: {} → {} ({}), esperado {e}", c["start"], c["finish"], c["totalSlackMinutes"]));
        }
    }
}

#[test]
fn programas() {
    let all = cases("programa-");
    assert!(all.len() >= 2);
    let mut errors = vec![];
    for (name, case) in &all {
        let subs: Vec<(String, Option<Value>)> = case["subprojects"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), (!v.is_null()).then(|| v.clone())))
            .collect();
        let (doc, diags) = match combine(&case["program"], &subs, hitos_core::Lang::Es) {
            Ok(x) => x,
            Err(d) => {
                errors.push(format!("{name}: {d:?}"));
                continue;
            }
        };
        if doc != case["input"] {
            errors.push(format!("{name}: el combinado no coincide con input:\n{}", serde_json::to_string_pretty(&doc).unwrap()));
        }
        for code in case["combineCodes"].as_array().into_iter().flatten() {
            if !diags.iter().any(|d| Some(d.code) == code.as_str()) {
                errors.push(format!("{name}: falta {code}"));
            }
        }
        check_dates(name, &doc, case, &mut errors);
    }
    assert!(errors.is_empty(), "\n{}", errors.join("\n"));
}

#[test]
fn insertar() {
    let mut errors = vec![];
    for (name, case) in &cases("insertar-") {
        let (list, _) = match insert(&case["target"], &case["other"], case["under"].as_str(), case["prefix"].as_str()) {
            Ok(x) => x,
            Err(e) => {
                errors.push(format!("{name}: {}", e.render(hitos_core::Lang::Es)));
                continue;
            }
        };
        match ops::apply(&case["target"], &list) {
            Ok(doc) if doc == case["input"] => check_dates(name, &doc, case, &mut errors),
            Ok(doc) => errors.push(format!("{name}: el resultado no coincide con input:\n{}", serde_json::to_string_pretty(&doc).unwrap())),
            Err(d) => errors.push(format!("{name}: {d:?}")),
        }
    }
    assert!(errors.is_empty(), "\n{}", errors.join("\n"));
}

/// Same JSON value, numbers compared as numbers (1100 == 1100.0).
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Object(x), Value::Object(y)) => y.iter().all(|(k, v)| x.get(k).is_some_and(|w| same(w, v))),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same(a, b)),
        _ => a == b,
    }
}

#[test]
fn carteras() {
    use hitos_core::portfolio::{portfolio, Member};
    let all = cases("cartera-");
    assert!(all.len() >= 2);
    let mut errors = vec![];
    for (name, case) in &all {
        let p = &case["portfolio"];
        let members: Vec<Member> = p["plans"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(id, d)| Member { id: id.clone(), doc: (!d.is_null()).then(|| d.clone()), refs: Default::default() })
            .collect();
        let today = p["today"].as_str().and_then(hitos_core::calendar::parse_instant).map(|x| x.0.div_euclid(1440));
        let out = portfolio(&p["program"], &members, today, hitos_core::Lang::En);
        let e = &case["expect"];
        let order: Vec<&Value> = out["projects"].as_array().unwrap().iter().map(|x| &x["id"]).collect();
        if let Some(want) = e["order"].as_array() {
            if order != want.iter().collect::<Vec<_>>() {
                errors.push(format!("{name}: orden {order:?}, esperado {want:?}"));
            }
        }
        for k in ["milestones", "overloads"] {
            if !e[k].is_null() && !same(&out[k], &e[k]) {
                errors.push(format!("{name}: {k} {}, esperado {}", out[k], e[k]));
            }
        }
        if !same(&out["summary"], &e["summary"]) {
            errors.push(format!("{name}: resumen {}, esperado {}", out["summary"], e["summary"]));
        }
        for (id, want) in e["projects"].as_object().into_iter().flatten() {
            let Some(got) = out["projects"].as_array().unwrap().iter().find(|x| x["id"] == id.as_str()) else {
                errors.push(format!("{name}/{id}: falta"));
                continue;
            };
            for (k, v) in want.as_object().unwrap() {
                let g = if k == "reasons" { Value::from(got["reasons"].as_array().unwrap().iter().map(|r| r["code"].clone()).collect::<Vec<_>>()) } else { got[k].clone() };
                if !same(&g, v) {
                    errors.push(format!("{name}/{id}.{k}: {g}, esperado {v}"));
                }
            }
        }
    }
    assert!(errors.is_empty(), "
{}", errors.join("
"));
}
