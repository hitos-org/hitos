// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! References between projects (§5.5): what the `conformance/` cases do not check.

use hitos_core::reference::{refreshed, schedule_with, view};
use hitos_core::{input_hash, schedule_document, Options};
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn case(name: &str) -> Value {
    let p = format!("{}/../../conformance/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn loaded(c: &Value) -> BTreeMap<String, Option<Value>> {
    c["referenced"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), (!v.is_null()).then(|| v.clone()))).collect()
}

#[test]
fn el_plan_del_usuario_no_recibe_elementos_ajenos() {
    let c = case("referencia-entrega-a-tiempo");
    let (out, _) = schedule_with(&c["input"], &loaded(&c), Options::default()).unwrap();
    assert_eq!(out["items"], c["input"]["items"]);
    assert_eq!(out["links"], c["input"]["links"]);
    assert!(out.get("calendars").is_none());
    assert_eq!(out["computed"]["inputHash"], json!(input_hash(&c["input"])));
    // Rows follow the own ones, consecutively.
    assert_eq!(out["computed"]["items"]["T1"]["row"], 1);
    assert_eq!(out["computed"]["items"]["montaje"]["row"], 3);
}

#[test]
fn los_avisos_de_otro_plan_no_se_dan_en_este() {
    let c = case("referencia-entrega-tarde");
    let (_, d) = schedule_with(&c["input"], &loaded(&c), Options::default()).unwrap();
    assert!(d.iter().all(|x| !x.path.contains("ingenieria")), "{d:?}");
    let late: Vec<_> = d.iter().filter(|x| x.code == "HIT-M023").collect();
    assert_eq!(late.len(), 1);
    assert_eq!(late[0].path, "/links/0");
    assert!(late[0].msg.render(hitos_core::Lang::Es).contains("2 días"), "{}", late[0].msg.render(hitos_core::Lang::Es));
}

#[test]
fn los_diagnosticos_de_relaciones_apuntan_al_plan_original() {
    let c = case("referencia-errores");
    let (_, d) = schedule_with(&c["input"], &loaded(&c), Options::default()).unwrap();
    let mut m22: Vec<&str> = d.iter().filter(|x| x.code == "HIT-M022").map(|x| x.path.as_str()).collect();
    m22.sort();
    assert_eq!(m22, ["/links/0", "/links/1"]);
}

#[test]
fn la_cache_no_copia_datos_sensibles() {
    let other = json!({"hitos": "0.2", "project": {"id": "p", "name": "P", "start": "2027-01-04", "share": "full"},
        "resources": [{"id": "ana", "name": "Ana", "email": "ana@example.com", "rate": 50}],
        "items": [{"id": "A", "type": "task", "duration": "P1D", "notes": "precio pactado", "fixedCost": 900,
                   "publish": {"key": "a", "as": "delivers"}}],
        "assignments": [{"task": "A", "resource": "ana"}]});
    let v = view(&other).unwrap();
    let s = v.to_string();
    for bad in ["ana", "precio", "900", "50", "email", "Cost", "rate"] {
        assert!(!s.contains(bad), "{bad} en {s}");
    }
    let doc = json!({"hitos": "0.2", "project": {"id": "yo", "start": "2027-01-04"},
        "references": [{"id": "p", "project": "p", "source": "p.hitos"}], "items": [{"id": "T", "type": "task", "duration": "P1D"}]});
    let l = BTreeMap::from([("p".to_string(), Some(other))]);
    let r = refreshed(&doc, &l, "2027-01-05T09:00");
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].1["readAt"], "2027-01-05T09:00");
    assert_eq!(r[0].1["items"][0]["start"], "2027-01-04T08:00");
}

#[test]
fn dos_planes_pueden_referenciarse_mutuamente() {
    let a = json!({"hitos": "0.2", "project": {"id": "a", "start": "2027-01-04"},
        "references": [{"id": "b", "project": "b", "source": "b.hitos"}],
        "items": [{"id": "A1", "type": "milestone", "publish": {"key": "a1", "as": "delivers"}}]});
    let b = json!({"hitos": "0.2", "project": {"id": "b", "start": "2027-01-04"},
        "references": [{"id": "a", "project": "a", "source": "a.hitos"}],
        "items": [{"id": "B1", "type": "task", "duration": "P1D", "publish": {"key": "b1", "as": "needs"}}],
        "links": [{"from": "a#a1", "to": "B1", "type": "FS"}]});
    // Each is computed with the cache it holds of the other (here none): there is no loop.
    let l = BTreeMap::from([("b".to_string(), Some(b.clone()))]);
    let (out, _) = schedule_with(&a, &l, Options::default()).unwrap();
    assert_eq!(out["computed"]["items"]["b:B1"]["start"], "2027-01-04T08:00");
    assert!(schedule_document(&b, Options::default()).is_ok());
}

#[test]
fn sin_referencias_el_calculo_no_cambia() {
    let doc = json!({"hitos": "0.1", "project": {"start": "2027-01-04"}, "items": [{"id": "A", "type": "task", "duration": "P1D"}]});
    let (out, _) = schedule_document(&doc, Options::default()).unwrap();
    assert!(out["computed"].get("references").is_none());
}

fn obra() -> Value {
    let c = case("referencia-no-disponible");
    c["input"].clone()
}

#[test]
fn vincular_por_clave_o_por_fila_publica_la_tarea_propia() {
    use hitos_core::edit::set_predecessors;
    let doc = obra();
    // By key: the own task is published as "needs".
    let ops = set_predecessors(&doc, "T1", "montaje#estructura").unwrap();
    assert!(ops.iter().any(|o| o["path"] == "/links/montaje#estructura/T1"), "{ops:?}");
    let p = ops.iter().find(|o| o["path"] == "/items/T1/publish").expect("publica T1");
    assert_eq!(p["value"]["as"], "needs");
    assert_eq!(p["value"]["from"], "montaje#estructura");
    // By row: T1 is 1; then montaje (2), F1 (3) and E1 (4).
    let ops = set_predecessors(&doc, "T1", "4").unwrap();
    assert!(ops.iter().any(|o| o["path"] == "/links/montaje#estructura/T1"), "{ops:?}");
    // A foreign unpublished item (summary task F1, row 3) is linked by its id; a key that does not exist, is not.
    let ops = set_predecessors(&doc, "T1", "3").unwrap();
    assert!(ops.iter().any(|o| o["path"] == "/links/montaje:F1/T1"), "{ops:?}");
    assert!(set_predecessors(&doc, "T1", "montaje#nada").is_err());
    assert!(set_predecessors(&doc, "T1", "otro#x").is_err());
}

#[test]
fn las_transacciones_rechazan_vinculos_dentro_de_otro_plan() {
    let doc = obra();
    let bad = json!([{"op": "add", "path": "/links/montaje#estructura/montaje#otra", "value": {"type": "FS"}}]);
    assert!(hitos_core::ops::apply(&doc, bad.as_array().unwrap()).is_err());
    // Removing the reference also removes its links, so the transaction is valid.
    let ops = hitos_core::edit::reference_remove(&doc, "montaje").unwrap();
    let out = hitos_core::ops::apply(&doc, &ops).unwrap();
    assert!(out["references"].as_array().is_none_or(|r| r.is_empty()));
    assert!(out["links"].as_array().is_none_or(|l| l.is_empty()));
}

#[test]
fn un_plan_que_no_publica_nada_se_ve_entero() {
    let other = json!({"hitos": "0.2", "project": {"id": "p", "name": "Planta", "start": "2027-01-04", "share": "published"},
        "items": [{"id": "A", "type": "task", "duration": "P3D"}, {"id": "B", "type": "task", "duration": "P2D"}],
        "links": [{"from": "A", "to": "B", "type": "FS"}]});
    let doc = json!({"hitos": "0.2", "project": {"id": "yo", "start": "2027-01-04"},
        "references": [{"id": "planta", "project": "p", "source": "p.hitos"}], "items": [{"id": "T", "type": "task", "duration": "P1D"}]});
    let l = BTreeMap::from([("planta".to_string(), Some(other))]);
    let (out, _) = schedule_with(&doc, &l, Options::default()).unwrap();
    // A Mon 4 → Wed 6; B Thu 7 → Fri 8.
    assert_eq!(out["computed"]["items"]["planta"]["start"], "2027-01-04T08:00");
    assert_eq!(out["computed"]["items"]["planta"]["finish"], "2027-01-08T17:00");
    assert_eq!(out["computed"]["references"][0]["items"][0]["ref"]["empty"], true);
    assert_eq!(out["computed"]["finish"], "2027-01-04T17:00", "no cuenta para el fin de este plan");
}

#[test]
fn vinculos_salientes_y_ciclos_entre_planes() {
    use hitos_core::reference::{cross_cycle, outgoing};
    // Obra: T1 → montaje:X (my T1 is predecessor of its X).
    let c = case("referencia-tarea-interna");
    let out = outgoing(&c["input"]);
    assert_eq!(out.len(), 1, "{out:?}");
    assert_eq!(out[0]["from"], "T1");
    assert_eq!(out[0]["item"], "X");
    // Montaje accepts "obra:T1 → X". Without more links there is no cycle.
    let montaje = c["referenced"]["montaje"].clone();
    assert!(cross_cycle(&montaje, &c["input"], "T1", "X").is_none());
    // If obra depended on F (montaje:F → T2) and montaje did F after X, accepting "T2 → X" would close the cycle X → F → T2 → X.
    let mut m2 = montaje.clone();
    m2["links"].as_array_mut().unwrap().push(json!({"from": "X", "to": "F", "type": "FS"}));
    let cyc = cross_cycle(&m2, &c["input"], "T2", "X").expect("ciclo");
    assert_eq!(cyc.first().map(String::as_str), Some("a:X"), "{cyc:?}");
    assert!(cyc.iter().any(|n| n == "b:T2"), "{cyc:?}");
}