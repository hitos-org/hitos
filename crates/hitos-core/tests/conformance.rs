// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Runs the public suite in `conformance/`. Each expected result was computed by hand.

use hitos_core::review::{review, ReviewOptions};
use hitos_core::{input_hash, parse_plan, schedule, schedule_document, Lang, Options};
use serde_json::{json, Value};
use std::fs;

fn cases() -> Vec<(String, Value)> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../conformance");
    let mut v: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .map(|p| (p.display().to_string(), serde_json::from_str(&fs::read_to_string(&p).unwrap()).unwrap()))
        .collect();
    v.sort_by(|a: &(String, Value), b| a.0.cmp(&b.0));
    v
}

#[test]
fn suite_de_conformidad() {
    let all = cases();
    assert!(all.len() >= 20);
    let mut errors = vec![];
    for (name, case) in &all {
        // Portfolio cases (§7.15) have their own runner (tests/programs.rs).
        if case["portfolio"].is_object() {
            continue;
        }
        // Referenced plans the host read (`null`: could not be read); without them, the cache is used.
        let res = match case["referenced"].as_object() {
            Some(m) => {
                let loaded = m.iter().map(|(k, v)| (k.clone(), (!v.is_null()).then(|| v.clone()))).collect();
                hitos_core::reference::schedule_with(&case["input"], &loaded, Options::default())
            }
            None => schedule_document(&case["input"], Options::default()),
        };
        if let Some(code) = case["fails"].as_str() {
            match res {
                Err(d) if d.iter().any(|x| x.code == code) => {}
                _ => errors.push(format!("{name}: debía fallar con {code}")),
            }
            continue;
        }
        let (out, diags) = match res {
            Ok(x) => x,
            Err(d) => {
                errors.push(format!("{name}: {d:?}"));
                continue;
            }
        };
        for (id, e) in case["expected"].as_object().into_iter().flatten() {
            let c = &out["computed"]["items"][id];
            if c["start"] != e[0] || c["finish"] != e[1] {
                errors.push(format!("{name}/{id}: {} → {}, esperado {} → {}", c["start"], c["finish"], e[0], e[1]));
            }
            if !e[2].is_null() && c["totalSlackMinutes"] != e[2] {
                errors.push(format!("{name}/{id}: holgura {}, esperada {}", c["totalSlackMinutes"], e[2]));
            }
        }
        for (id, e) in case["variance"].as_object().into_iter().flatten() {
            let c = &out["computed"]["items"][id];
            let got = json!([c["startVarianceDays"], c["finishVarianceDays"]]);
            if got != *e {
                errors.push(format!("{name}/{id}: variación {got}, esperada {e}"));
            }
        }
        for (id, e) in case["costs"].as_object().into_iter().flatten() {
            let got = if id.is_empty() { &out["computed"]["cost"] } else { &out["computed"]["items"][id]["cost"] };
            if got.as_f64() != e.as_f64() {
                errors.push(format!("{name}/{id}: costo {got}, esperado {e}"));
            }
        }
        if !case["projectVariance"].is_null() && out["computed"]["finishVarianceDays"] != case["projectVariance"] {
            errors.push(format!("{name}: variación del proyecto {}", out["computed"]["finishVarianceDays"]));
        }
        if !case["after"].is_null() {
            match hitos_core::events::detect(&case["input"], &case["after"]) {
                Ok(ev) => {
                    let got: Vec<Value> = ev.iter().map(|e| json!([e["type"], e["subject"], e["data"]["deltaDays"]])).collect();
                    if json!(got) != case["events"] {
                        errors.push(format!("{name}: eventos {}", json!(got)));
                    }
                }
                Err(d) => errors.push(format!("{name}: {d:?}")),
            }
        }
        // Spot checks of `computed` by JSON pointer.
        for (ptr, e) in case["check"].as_object().into_iter().flatten() {
            let got = out["computed"].pointer(ptr).cloned().unwrap_or(Value::Null);
            if got != *e && !(got.as_f64().is_some() && got.as_f64() == e.as_f64()) {
                errors.push(format!("{name}: {ptr} = {got}, esperado {e}"));
            }
        }
        // Cost by period (§7.9.1): spot checks of the result by JSON pointer.
        if let Some(pc) = case["periods"].as_object() {
            let day = |k: &str| hitos_core::calendar::parse_instant(pc[k].as_str().unwrap()).unwrap().0.div_euclid(1440);
            let step = hitos_core::usage::Step::parse(pc["step"].as_str().unwrap_or("week")).unwrap();
            let sch = schedule(parse_plan(&case["input"]).0.unwrap(), Options::default()).unwrap();
            let got = hitos_core::cost::by_period(&sch, day("from"), day("to"), step);
            for (ptr, e) in pc["check"].as_object().into_iter().flatten() {
                let g = got.pointer(ptr).cloned().unwrap_or(Value::Null);
                if !same(&g, e) {
                    errors.push(format!("{name}: periodos {ptr} = {g}, esperado {e}"));
                }
            }
        }
        // Weekly overview (§7.14): spot checks of the result by JSON pointer.
        if let Some(wc) = case["week"].as_object() {
            let today = wc.get("today").and_then(Value::as_str).map(|t| hitos_core::calendar::parse_instant(t).unwrap().0.div_euclid(1440));
            let weeks = wc.get("weeks").and_then(Value::as_u64).unwrap_or(2) as usize;
            let sch = schedule(parse_plan(&case["input"]).0.unwrap(), Options::default()).unwrap();
            match hitos_core::week::week(&case["input"], &sch, today, weeks, Lang::En) {
                Ok(got) => {
                    for (ptr, e) in wc["check"].as_object().into_iter().flatten() {
                        let g = got.pointer(ptr).cloned().unwrap_or(Value::Null);
                        if !same(&g, e) {
                            errors.push(format!("{name}: semana {ptr} = {g}, esperado {e}"));
                        }
                    }
                }
                Err(m) => errors.push(format!("{name}: semana {m:?}")),
            }
        }
        if !case["critical"].is_null() && out["computed"]["criticalPath"] != case["critical"] {
            errors.push(format!("{name}: ruta {}", out["computed"]["criticalPath"]));
        }
        // Plan review: codes of the findings in order, with default options.
        if !case["review"].is_null() {
            match review(&case["input"], &ReviewOptions::default(), Lang::En) {
                Ok(r) => {
                    let got: Vec<Value> = r["findings"].as_array().unwrap().iter().map(|f| f["code"].clone()).collect();
                    if json!(got) != case["review"] {
                        errors.push(format!("{name}: revisión {}", json!(got)));
                    }
                    for (ptr, e) in case["reviewCheck"].as_object().into_iter().flatten() {
                        let got = r.pointer(ptr).cloned().unwrap_or(Value::Null);
                        if got != *e && !(got.as_f64().is_some() && got.as_f64() == e.as_f64()) {
                            errors.push(format!("{name}: revisión {ptr} = {got}, esperado {e}"));
                        }
                    }
                }
                Err(d) => errors.push(format!("{name}: revisión {d:?}")),
            }
        }
        for code in case["codes"].as_array().into_iter().flatten() {
            if !diags.iter().any(|d| Some(d.code) == code.as_str()) {
                errors.push(format!("{name}: falta {code}"));
            }
        }
    }
    assert!(errors.is_empty(), "\n{}", errors.join("\n"));
}

/// Equal JSON, with numbers compared by value (40.0 = 40).
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
        (Value::Number(_), Value::Number(_)) => a.as_f64() == b.as_f64(),
        _ => a == b,
    }
}

#[test]
fn determinista_y_conserva_campos_ajenos() {
    let doc = json!({"hitos":"0.1","x-futuro":{"a":1},"project":{"start":"2027-01-04","y":2},
        "items":[{"id":"B","type":"task","duration":"P1D","z":3},{"id":"A","type":"task","duration":"P1D"}],
        "links":[],"extensions":{"acme.com":{"k":true}}});
    let (a, _) = schedule_document(&doc, Options::default()).unwrap();
    let (b, _) = schedule_document(&doc, Options::default()).unwrap();
    assert_eq!(a.to_string(), b.to_string());
    assert_eq!(a["x-futuro"]["a"], 1);
    assert_eq!(a["project"]["y"], 2);
    assert_eq!(a["items"][0]["z"], 3);
    assert_eq!(a["extensions"]["acme.com"]["k"], true);
}

#[test]
fn la_huella_ignora_computed_y_el_orden_de_claves() {
    let a: Value = serde_json::from_str(r#"{"hitos":"0.1","b":1,"a":{"y":1,"x":2}}"#).unwrap();
    let b: Value = serde_json::from_str(r#"{"a":{"x":2,"y":1},"hitos":"0.1","b":1,"computed":{"z":9}}"#).unwrap();
    assert_eq!(input_hash(&a), input_hash(&b));
    // 40.0 and 40 are the same number for the viewer (JavaScript): the fingerprint too.
    let f: Value = serde_json::from_str(r#"{"hitos":"0.1","b":1.0,"a":{"y":1,"x":2}}"#).unwrap();
    assert_eq!(input_hash(&a), input_hash(&f));
    let c: Value = serde_json::from_str(r#"{"hitos":"0.1","b":2,"a":{"y":1,"x":2}}"#).unwrap();
    assert_ne!(input_hash(&a), input_hash(&c));
}

#[test]
fn factor_determinante() {
    let doc = json!({"hitos":"0.1","project":{"start":"2027-01-04"},
        "items":[{"id":"A","type":"task","duration":"P5D"},{"id":"C","type":"task","duration":"P4D"}],
        "links":[{"from":"A","to":"C","type":"FS","lag":"P2D"}]});
    let (p, _) = parse_plan(&doc);
    let s = schedule(p.unwrap(), Options::default()).unwrap();
    let c = s.to_computed(&doc);
    assert_eq!(c["items"]["C"]["driver"], json!({"kind":"link","from":"A","type":"FS"}));
    assert_eq!(c["items"]["A"]["driver"], json!({"kind":"project_start"}));
}
