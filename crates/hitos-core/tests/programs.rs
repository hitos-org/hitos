// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Programs and insertion end to end with the `conformance/programa-*` and `insertar-*` cases.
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
