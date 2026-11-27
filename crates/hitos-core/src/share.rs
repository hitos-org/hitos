// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Copy for sharing: removes sensitive data from the plan by category and recalculates it.
//!
//! Pure, deterministic function: doesn't touch the original document. What never travels in a `.hitos`
//! (credentials, runtime state, history) needn't be removed; this removes what does travel.

use crate::i18n::{t, Lang, Msg};
use crate::msg;
use crate::{schedule_document, Diagnostic, Options};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Categories: stable id (the Spanish CLI one), catalog key of the description and whether it is
/// removed by default. The CLI also accepts the English and German names (`category`).
pub const CATEGORIES: [(&str, &str, bool); 9] = [
    ("costos", "share.cat.costos", true),
    ("emails", "share.cat.emails", true),
    ("empresa", "share.cat.empresa", true),
    ("notas", "share.cat.notas", true),
    ("triggers", "share.cat.triggers", true),
    ("extensiones", "share.cat.extensiones", true),
    ("lineas-base", "share.cat.lineas-base", false),
    ("avance", "share.cat.avance", false),
    ("recursos", "share.cat.recursos", false),
];

/// Category name in the language (`costs`, `costos`, `kosten`).
pub fn category_name(lang: Lang, id: &str) -> &'static str {
    let i = CATEGORIES.iter().position(|c| c.0 == id).unwrap_or(0);
    let row = ALIASES[i];
    match lang {
        Lang::En | Lang::EnUs => row[0],
        Lang::Es => CATEGORIES[i].0,
        Lang::De => row[1],
    }
}

/// English and German names of each category, in the order of `CATEGORIES`.
const ALIASES: [[&str; 2]; 9] = [
    ["costs", "kosten"],
    ["emails", "emails"],
    ["company", "firma"],
    ["notes", "notizen"],
    ["triggers", "trigger"],
    ["extensions", "erweiterungen"],
    ["baselines", "basisplaene"],
    ["progress", "fortschritt"],
    ["resources", "ressourcen"],
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShareOptions {
    /// Categories to remove.
    pub without: BTreeSet<&'static str>,
}

impl Default for ShareOptions {
    fn default() -> Self {
        ShareOptions { without: CATEGORIES.iter().filter(|c| c.2).map(|c| c.0).collect() }
    }
}

/// Id of a category from its name in any of the three languages.
pub fn category(name: &str) -> Result<&'static str, Msg> {
    let n = crate::matching::fold(name.trim()).replace(['_', ' '], "-");
    let n = match n.as_str() {
        "lineasbase" | "baseline" | "basisplan" | "basisplane" | "basisplaene" => "lineas-base",
        "email" | "correos" | "e-mails" | "mails" => "emails",
        "cost" | "kosten" | "costs" | "costes" => "costos",
        "company" | "firma" | "unternehmen" => "empresa",
        "notes" | "note" | "notizen" => "notas",
        "trigger" => "triggers",
        "extensions" | "erweiterungen" => "extensiones",
        "baselines" => "lineas-base",
        "progress" | "fortschritt" => "avance",
        "resources" | "ressourcen" => "recursos",
        o => o,
    }
    .to_string();
    CATEGORIES.iter().map(|c| c.0).find(|c| *c == n).ok_or_else(|| msg!("share.unknown_category", name = name, valid = msg!("share.category_list")))
}

impl ShareOptions {
    /// Exactly these categories.
    pub fn only<S: AsRef<str>>(list: &[S]) -> Result<Self, Msg> {
        let mut without = BTreeSet::new();
        for s in list {
            if !s.as_ref().trim().is_empty() {
                without.insert(category(s.as_ref())?);
            }
        }
        Ok(ShareOptions { without })
    }

    /// All categories.
    pub fn all() -> Self {
        ShareOptions { without: CATEGORIES.iter().map(|c| c.0).collect() }
    }

    /// The starting ones (`all` or the defaults), plus `add` and minus `keep`.
    pub fn adjusted<S: AsRef<str>>(all: bool, add: &[S], keep: &[S]) -> Result<Self, Msg> {
        let mut o = if all { Self::all() } else { Self::default() };
        o.without.extend(Self::only(add)?.without);
        for k in Self::only(keep)?.without {
            o.without.remove(k);
        }
        Ok(o)
    }
}

/// Removes the given keys from the object; returns how many there were.
fn take(v: &mut Value, keys: &[&str]) -> usize {
    let Some(o) = v.as_object_mut() else { return 0 };
    keys.iter().filter(|k| o.shift_remove(**k).is_some()).count()
}

/// Removes the given keys throughout the tree.
fn take_deep(v: &mut Value, keys: &[&str]) -> usize {
    let mut n = 0;
    match v {
        Value::Object(o) => {
            for k in keys {
                if o.shift_remove(*k).is_some() {
                    n += 1;
                }
            }
            for x in o.values_mut() {
                n += take_deep(x, keys);
            }
        }
        Value::Array(a) => {
            for x in a {
                n += take_deep(x, keys);
            }
        }
        _ => {}
    }
    n
}

fn list_mut<'a>(doc: &'a mut Value, k: &str) -> impl Iterator<Item = &'a mut Value> {
    doc.get_mut(k).and_then(Value::as_array_mut).into_iter().flatten()
}

/// Walks the document sections except those with their own category (or that are cache).
fn take_in_sections(doc: &mut Value, keys: &[&str]) -> usize {
    let Some(o) = doc.as_object_mut() else { return 0 };
    o.iter_mut().filter(|(k, _)| !["computed", "triggers", "extensions"].contains(&k.as_str())).map(|(_, v)| take_deep(v, keys)).sum()
}

type Counts = Vec<(&'static str, usize)>;

/// Applies a category. Returns what was removed: catalog key with «singular|plural» (or fixed, like
/// «the currency») and how many.
fn apply(cat: &str, doc: &mut Value) -> Counts {
    match cat {
        "costos" => {
            let mut rates = 0;
            for r in list_mut(doc, "resources") {
                rates += r.get("rates").and_then(Value::as_array).map_or(0, Vec::len);
                take(r, &["rates"]);
                take(r, &["costPerUse", "standardRate", "overtimeRate"]);
            }
            let mut fixed = 0;
            let mut actual = 0;
            for it in list_mut(doc, "items") {
                fixed += take(it, &["fixedCost", "fixedCostAccrual"]);
                actual += take(it, &["actualCost"]);
            }
            let mut amounts = 0;
            for a in list_mut(doc, "assignments") {
                amounts += take(a, &["amount", "cost", "actualCost"]);
            }
            let mut bl = 0;
            for b in list_mut(doc, "baselines") {
                bl += take(b, &["cost"]);
                for (_, e) in b.get_mut("items").and_then(Value::as_object_mut).into_iter().flatten() {
                    bl += take(e, &["cost"]);
                }
            }
            let cur = doc.get_mut("project").map_or(0, |p| take(p, &["currency"]));
            vec![("share.n.rates", rates), ("share.n.fixed_costs", fixed), ("share.n.actual_costs", actual), ("share.n.amounts", amounts), ("share.n.baseline_costs", bl), ("share.n.currency", cur)]
        }
        "emails" => vec![("share.n.emails", take_in_sections(doc, &["email", "emails"]))],
        "empresa" => {
            let mut n = 0;
            for r in list_mut(doc, "resources") {
                n += take(r, &["company", "group", "organization"]);
            }
            n += doc.get_mut("project").map_or(0, |p| take(p, &["company", "organization", "client"]));
            vec![("share.n.company", n)]
        }
        "notas" => {
            let n = take_in_sections(doc, &["notes", "note", "description", "comment", "comments"]);
            let mut reasons = 0;
            for l in list_mut(doc, "links") {
                reasons += take(l, &["reason"]);
            }
            // A blocked item stays blocked; only the reason, free text, goes.
            let mut blocked = 0;
            for it in list_mut(doc, "items") {
                if it.get("blocked").is_some_and(Value::is_string) {
                    it["blocked"] = json!(true);
                    blocked += 1;
                }
            }
            vec![("share.n.notes", n), ("share.n.link_reasons", reasons), ("share.n.blocked_reasons", blocked)]
        }
        "triggers" => {
            let n = doc.get("triggers").and_then(Value::as_array).map_or(0, Vec::len);
            take(doc, &["triggers"]);
            vec![("share.n.triggers", n)]
        }
        "extensiones" => {
            let n = take_deep(doc, &["extensions"]);
            vec![("share.n.extensions", n)]
        }
        "lineas-base" => {
            let n = doc.get("baselines").and_then(Value::as_array).map_or(0, Vec::len);
            take(doc, &["baselines"]);
            let active = doc.get_mut("project").map_or(0, |p| take(p, &["baseline"]));
            vec![("share.n.baselines", n.max(active))]
        }
        "avance" => {
            let mut n = 0;
            for it in list_mut(doc, "items") {
                n += (take(it, &["actualStart", "actualFinish", "percentComplete", "remainingDuration", "actualCost", "actualWork"]) > 0) as usize;
            }
            for a in list_mut(doc, "assignments") {
                take(a, &["actualStart", "actualFinish", "actualWork", "actualCost", "percentWorkComplete"]);
            }
            let sd = doc.get_mut("project").map_or(0, |p| take(p, &["statusDate"]));
            vec![("share.n.progress_items", n), ("share.n.status_date", sd)]
        }
        "recursos" => vec![("share.n.anonymized", anonymize(doc, Lang::En))],
        _ => vec![],
    }
}

/// Renames resources to «Resource 1…» and their ids to «R1…» (an id often carries the name),
/// with their assignments; a calendar used only by that resource is renamed likewise.
fn anonymize(doc: &mut Value, lang: Lang) -> usize {
    let res: Vec<(String, Option<String>)> = doc
        .get("resources")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|r| (r["id"].as_str().unwrap_or("").to_string(), r["calendar"].as_str().map(String::from)))
        .collect();
    if res.is_empty() {
        return 0;
    }
    let ids: BTreeMap<String, String> = res.iter().enumerate().map(|(i, (id, _))| (id.clone(), format!("R{}", i + 1))).collect();
    // Calendars used by other elements besides a single resource: those are left alone.
    let mut uses: BTreeMap<String, usize> = BTreeMap::new();
    for (_, c) in &res {
        if let Some(c) = c {
            *uses.entry(c.clone()).or_default() += 1;
        }
    }
    let mut shared: BTreeSet<String> = uses.iter().filter(|(_, n)| **n > 1).map(|(k, _)| k.clone()).collect();
    let mut mark = |v: Option<&Value>| {
        if let Some(c) = v.and_then(Value::as_str) {
            shared.insert(c.to_string());
        }
    };
    mark(doc.pointer("/project/calendar"));
    for it in doc.get("items").and_then(Value::as_array).into_iter().flatten() {
        mark(it.get("calendar"));
    }
    for l in doc.get("links").and_then(Value::as_array).into_iter().flatten() {
        mark(l.get("lagCalendar"));
    }
    for c in doc.get("calendars").and_then(Value::as_array).into_iter().flatten() {
        mark(c.get("base"));
    }
    let taken: BTreeSet<String> = doc.get("calendars").and_then(Value::as_array).into_iter().flatten().filter_map(|c| c["id"].as_str().map(String::from)).collect();
    let mut cals: BTreeMap<String, (String, usize)> = BTreeMap::new();
    for (i, (_, c)) in res.iter().enumerate() {
        let Some(c) = c.as_ref().filter(|c| !shared.contains(*c) && taken.contains(*c)) else { continue };
        let mut new = format!("res-R{}", i + 1);
        while taken.contains(&new) && &new != c {
            new.push('x');
        }
        cals.insert(c.clone(), (new, i + 1));
    }
    let mut n = 0;
    for (i, r) in list_mut(doc, "resources").enumerate() {
        let id = r["id"].as_str().unwrap_or("").to_string();
        r["id"] = json!(ids[&id]);
        r["name"] = json!(msg!("share.resource_n", n = i + 1).render(lang));
        take(r, &["code", "initials", "aliases", "email", "emails", "company", "group", "organization"]);
        if let Some(c) = r["calendar"].as_str().and_then(|c| cals.get(c)) {
            r["calendar"] = json!(c.0);
        }
        n += 1;
    }
    for a in list_mut(doc, "assignments") {
        if let Some(new) = a["resource"].as_str().and_then(|r| ids.get(r)) {
            a["resource"] = json!(new);
        }
    }
    for it in list_mut(doc, "items") {
        if let Some(new) = it["responsible"].as_str().and_then(|r| ids.get(r)) {
            it["responsible"] = json!(new);
        }
    }
    for c in list_mut(doc, "calendars") {
        if let Some((new, i)) = c["id"].as_str().and_then(|id| cals.get(id)).cloned() {
            c["id"] = json!(new);
            if c.get("name").is_some() {
                c["name"] = json!(msg!("share.resource_calendar_n", n = i).render(lang));
            }
        }
    }
    n
}

/// Cost fields of `computed`: the engine always writes them, even when zero.
fn strip_computed_costs(c: &mut Value) {
    const K: [&str; 7] = ["cost", "actualCost", "remainingCost", "baselineCost", "costVariance", "currency", "costByKind"];
    take(c, &K);
    for (_, it) in c.get_mut("items").and_then(Value::as_object_mut).into_iter().flatten() {
        take(it, &K);
        for a in it.get_mut("assignments").and_then(Value::as_array_mut).into_iter().flatten() {
            take(a, &["cost", "actualCost"]);
        }
    }
    for (_, r) in c.get_mut("resources").and_then(Value::as_object_mut).into_iter().flatten() {
        take(r, &["cost", "actualCost"]);
    }
}

/// Email-like texts (`a@b.c`) left in the document, not counting `computed`.
fn emails_left(v: &Value) -> usize {
    match v {
        Value::String(s) => s.split(|c: char| c.is_whitespace() || "<>,;\"'()".contains(c)).filter(|w| looks_like_email(w)).count(),
        Value::Array(a) => a.iter().map(emails_left).sum(),
        Value::Object(o) => o.iter().filter(|(k, _)| k.as_str() != "computed").map(|(_, x)| emails_left(x)).sum(),
        _ => 0,
    }
}

fn looks_like_email(w: &str) -> bool {
    let w = w.trim_start_matches("mailto:");
    let Some((a, b)) = w.split_once('@') else { return false };
    !a.is_empty() && b.contains('.') && !b.starts_with('.') && !b.ends_with('.') && b.chars().all(|c| c.is_alphanumeric() || c == '.' || c == '-')
}

/// Text with a number: the catalog template is «singular|plural» with `{n}`, or a fixed text.
pub fn plural(lang: Lang, key: &str, n: usize) -> String {
    let tpl = t(lang, key);
    let pick = match tpl.split_once('|') {
        Some((one, many)) => if n == 1 { one.to_string() } else { many.to_string() },
        None => tpl,
    };
    pick.replace("{n}", &n.to_string())
}

/// «2 rates, the currency»: only what was there.
fn counts_text(lang: Lang, c: Counts) -> String {
    c.into_iter().filter(|x| x.1 > 0).map(|(k, n)| plural(lang, k, n)).collect::<Vec<_>>().join(", ")
}

/// What remains visible to the recipient.
fn visible(doc: &Value, anonymized: bool, lang: Lang) -> String {
    let items = doc.get("items").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
    let count = |t: &str| items.iter().filter(|i| i["type"] == t).count();
    let links = doc.get("links").and_then(Value::as_array).map_or(0, Vec::len);
    let mut parts = vec![plural(lang, "share.n.tasks", count("task"))];
    for (n, key) in [(count("milestone"), "share.n.milestones"), (count("summary"), "share.n.summaries"), (links, "share.n.links")] {
        if n > 0 {
            parts.push(plural(lang, key, n));
        }
    }
    let cals = doc.get("calendars").and_then(Value::as_array).map_or(0, Vec::len);
    if cals > 0 {
        parts.push(plural(lang, "share.n.calendars", cals));
    }
    let res = doc.get("resources").and_then(Value::as_array).map_or(0, Vec::len);
    if res > 0 {
        parts.push(plural(lang, if anonymized { "share.n.resources_anonymized" } else { "share.n.resources_named" }, res));
    }
    msg!("share.visible", parts = parts.join(", ")).render(lang)
}

/// Copy of the plan without the given categories, recalculated (new `computed` and correct `inputHash`),
/// and a report as text lines in `lang` (which is also the language of the anonymized names).
/// Error if the plan can't be calculated.
pub fn redact(doc: &Value, opt: &ShareOptions, lang: Lang) -> Result<(Value, Vec<String>), Vec<Diagnostic>> {
    let mut out = doc.clone();
    if let Some(o) = out.as_object_mut() {
        o.shift_remove("computed");
    }
    let mut report = vec![];
    let mut empty = vec![];
    for (cat, label, _) in CATEGORIES {
        if !opt.without.contains(cat) {
            continue;
        }
        let counts = if cat == "recursos" { vec![("share.n.anonymized", anonymize(&mut out, lang))] } else { apply(cat, &mut out) };
        let parts = counts_text(lang, counts);
        if parts.is_empty() {
            empty.push(category_name(lang, cat));
        } else {
            report.push(msg!("share.removed", label = t(lang, label), parts = parts).render(lang));
        }
    }
    if !empty.is_empty() {
        report.push(msg!("share.nothing_to_remove", list = empty.join(", ")).render(lang));
    }
    // What is kept and has data: flagged so it doesn't go unnoticed.
    for (cat, label, _) in CATEGORIES {
        if opt.without.contains(cat) || cat == "recursos" {
            continue;
        }
        let found = counts_text(lang, apply(cat, &mut out.clone()));
        if !found.is_empty() {
            report.push(msg!("share.kept", label = t(lang, label), found = found).render(lang));
        }
    }
    let (mut scheduled, _) = schedule_document(&out, Options::default())?;
    if opt.without.contains("costos") {
        if let Some(c) = scheduled.get_mut("computed") {
            strip_computed_costs(c);
        }
    }
    if opt.without.contains("avance") {
        let before = schedule_document(&{
            let mut d = doc.clone();
            if let Some(o) = d.as_object_mut() {
                o.shift_remove("computed");
            }
            d
        }, Options::default())
        .ok()
        .map(|x| x.0);
        let dates = |d: &Value| -> Map<String, Value> {
            d["computed"]["items"].as_object().map(|m| m.iter().map(|(k, v)| (k.clone(), json!([v["start"], v["finish"]]))).collect()).unwrap_or_default()
        };
        if let Some(b) = before {
            let (a, b) = (dates(&scheduled), dates(&b));
            let moved = a.iter().filter(|(k, v)| b.get(*k).is_some_and(|x| x != *v)).count();
            if moved > 0 {
                report.push(msg!("share.progress_moved", moved = plural(lang, "share.n.items_change", moved)).render(lang));
            }
        }
    }
    report.push(visible(&scheduled, opt.without.contains("recursos"), lang));
    if opt.without.contains("emails") {
        let left = emails_left(&scheduled);
        if left > 0 {
            report.push(msg!("share.emails_left", what = plural(lang, "share.n.texts_left", left)).render(lang));
        }
    }
    if opt.without.contains("recursos") && !opt.without.contains("extensiones") && scheduled.pointer("/extensions/msproject/resources").is_some() {
        report.push(t(lang, "share.warn_extensions"));
    }
    if opt.without.contains("recursos") && !opt.without.contains("triggers") && scheduled.get("triggers").and_then(Value::as_array).is_some_and(|t| !t.is_empty()) {
        report.push(t(lang, "share.warn_triggers"));
    }
    Ok((scheduled, report))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input_hash;

    fn plan() -> Value {
        json!({
            "hitos": "0.1",
            "project": {"id": "p", "name": "Obra", "start": "2027-01-04", "statusDate": "2027-01-06", "currency": "EUR", "baseline": "BL0", "company": "Constructora Pérez"},
            "calendars": [{"id": "res-R-tomas", "name": "Ausencias de Tomás", "base": "standard", "holidays": ["2027-01-15"]}],
            "items": [
                {"id": "A", "type": "task", "name": "Excavar", "duration": "P3D", "fixedCost": 1234.5, "notes": "Ojo con el vecino",
                 "actualStart": "2027-01-04", "percentComplete": 50, "extensions": {"msproject": {"uid": 7}}},
                {"id": "B", "type": "task", "name": "Cimentar", "duration": "P2D", "actualCost": 777.25},
                {"id": "M", "type": "milestone", "name": "Fin"}
            ],
            "links": [{"from": "A", "to": "B", "reason": "Hay que esperar al hormigón"}, {"from": "B", "to": "M"}],
            "resources": [
                {"id": "R-tomas", "name": "Tomás Pérez", "email": "tomas@empresa.com", "company": "Montajes SL", "group": "Obra civil",
                 "calendar": "res-R-tomas", "rates": [{"hour": 43.21, "perUse": 9.87}]},
                {"id": "R-viaje", "name": "Viajes", "type": "cost"}
            ],
            "assignments": [{"task": "A", "resource": "R-tomas"}, {"task": "B", "resource": "R-viaje", "amount": 555.55}],
            "baselines": [{"id": "BL0", "name": "Contrato", "items": {"A": {"start": "2027-01-04T08:00", "finish": "2027-01-06T17:00", "cost": 999.99}}}],
            "triggers": [{"id": "aviso", "on": {"event": "hitos.item.finish_changed"}, "do": [{"action": "notify", "connector": "mail", "input": {"to": "jefa@empresa.com"}}]}],
            "extensions": {"msproject": {"saveVersion": 14}}
        })
    }

    fn text(v: &Value) -> String {
        serde_json::to_string(v).unwrap()
    }

    #[test]
    fn por_defecto_no_quedan_correos_tarifas_ni_costos() {
        let (out, report) = redact(&plan(), &ShareOptions::default(), Lang::Es).unwrap();
        let s = text(&out);
        for secret in ["tomas@empresa.com", "jefa@empresa.com", "43.21", "9.87", "1234.5", "777.25", "555.55", "999.99", "Montajes", "Obra civil",
            "Constructora", "vecino", "hormigón", "EUR", "msproject", "saveVersion"] {
            assert!(!s.contains(secret), "queda {secret} en {s}");
        }
        // computed without a single cost field
        let c = &out["computed"];
        assert!(!text(c).contains("ost\""), "computed con costos: {c}");
        assert!(c.get("currency").is_none());
        assert_eq!(c["inputHash"], json!(input_hash(&out)));
        // What isn't in the default categories is kept
        assert_eq!(out["resources"][0]["name"], "Tomás Pérez");
        assert_eq!(out["items"][0]["percentComplete"], 50);
        assert_eq!(out["project"]["baseline"], "BL0");
        assert!(out["triggers"].is_null() && out["extensions"].is_null());
        assert!(report.iter().any(|l| l.starts_with("Se conserva. Líneas base")), "{report:?}");
        assert!(report.iter().any(|l| l.starts_with("Queda visible: 2 tareas, 1 hito")), "{report:?}");
        // The original doesn't change
        assert_eq!(plan()["resources"][0]["email"], "tomas@empresa.com");
    }

    #[test]
    fn cada_categoria_quita_solo_lo_suyo() {
        let base = plan();
        let one = |c: &str| redact(&base, &ShareOptions::only(&[c]).unwrap(), Lang::Es).unwrap().0;

        let d = one("costos");
        assert!(d["resources"][0].get("rates").is_none() && d["items"][0].get("fixedCost").is_none() && d["items"][1].get("actualCost").is_none());
        assert!(d["assignments"][1].get("amount").is_none() && d["baselines"][0]["items"]["A"].get("cost").is_none() && d["project"].get("currency").is_none());
        assert_eq!(d["resources"][0]["email"], "tomas@empresa.com");
        assert!(d["computed"].get("cost").is_none() && d["computed"]["items"]["A"].get("cost").is_none());

        let d = one("emails");
        assert!(d["resources"][0].get("email").is_none());
        assert!(d["resources"][0].get("rates").is_some() && d["computed"].get("cost").is_some());

        let d = one("empresa");
        assert!(d["resources"][0].get("company").is_none() && d["resources"][0].get("group").is_none() && d["project"].get("company").is_none());

        let d = one("notas");
        assert!(d["items"][0].get("notes").is_none() && d["links"][0].get("reason").is_none());
        assert_eq!(d["links"][0]["from"], "A");

        let d = one("triggers");
        assert!(d.get("triggers").is_none());
        assert_eq!(text(&d["items"]), text(&base["items"]));

        let d = one("extensiones");
        assert!(d.get("extensions").is_none() && d["items"][0].get("extensions").is_none());

        let d = one("lineas-base");
        assert!(d.get("baselines").is_none() && d["project"].get("baseline").is_none() && d["computed"].get("baselineFinish").map_or(true, Value::is_null));

        let d = one("avance");
        assert!(d["items"][0].get("actualStart").is_none() && d["items"][0].get("percentComplete").is_none() && d["project"].get("statusDate").is_none());
        assert!(d["items"][1].get("actualCost").is_none());

        let d = one("recursos");
        assert_eq!(d["resources"][0]["name"], "Recurso 1");
        assert_eq!(d["resources"][0]["id"], "R1");
        assert_eq!(d["resources"][1]["id"], "R2");
        assert_eq!(d["assignments"][0]["resource"], "R1");
        assert_eq!(d["resources"][0]["calendar"], "res-R1");
        assert_eq!(d["calendars"][0]["id"], "res-R1");
        let s = text(&d);
        assert!(!s.contains("Tomás") && !s.contains("tomas@") && !s.contains("R-tomas"), "{s}");
        assert!(d["computed"]["resources"].get("R1").is_some());

        for c in CATEGORIES {
            let d = one(c.0);
            assert_eq!(d["computed"]["inputHash"], json!(input_hash(&d)), "{}", c.0);
        }
    }

    #[test]
    fn todo_y_categorias_desconocidas() {
        let (out, report) = redact(&plan(), &ShareOptions::all(), Lang::Es).unwrap();
        assert!(out.get("baselines").is_none() && out["resources"][0]["name"] == "Recurso 1");
        assert!(report.iter().any(|l| l.contains("cambia")) || report.iter().any(|l| l.contains("cambian")), "{report:?}");
        assert!(!report.iter().any(|l| l.starts_with("Se conserva")));
        let e = ShareOptions::only(&["costos", "sueldos"]).unwrap_err().render(Lang::Es);
        assert!(e.contains("sueldos") && e.contains("lineas-base"), "{e}");
        let o = ShareOptions::adjusted(false, &["avance"], &["costos"]).unwrap();
        assert!(o.without.contains("avance") && !o.without.contains("costos") && o.without.contains("emails"));
        // Deterministic
        assert_eq!(text(&redact(&plan(), &ShareOptions::all(), Lang::Es).unwrap().0), text(&out));
    }

    #[test]
    fn avisa_de_correos_en_campos_conservados() {
        let mut p = plan();
        p["items"][1]["name"] = json!("Llamar a ana@x.com");
        let (_, report) = redact(&p, &ShareOptions::default(), Lang::Es).unwrap();
        assert!(report.iter().any(|l| l.starts_with("Aviso: queda 1 texto")), "{report:?}");
    }
}
